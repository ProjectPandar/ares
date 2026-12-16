use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

#[path = "native_cleanup_attempt_fs.rs"]
mod fs_helpers;
use fs_helpers::{
    MirrorMap, copy_baseline, mirror_dir, mirror_escaping_inputs, move_path, normalize_lexical,
    promote_cwd, remove_path,
};

struct ParsedOutput {
    flag: String,
    value: String,
    value_index: usize,
    inline: bool,
}

struct Redirected {
    sandbox: PathBuf,
    canonical: PathBuf,
}

struct MappedOutput {
    sandbox: PathBuf,
    canonical: PathBuf,
    mutable: Option<PathBuf>,
    rewrite: bool,
}

pub(crate) struct AttemptPlan {
    pub(crate) root: PathBuf,
    pub(crate) cwd: PathBuf,
    pub(crate) tmp: PathBuf,
    pub(crate) args: Vec<OsString>,
    source_cwd: PathBuf,
    excluded_artifact: Option<PathBuf>,
    mirror: MirrorMap,
    redirected: Vec<Redirected>,
}

impl AttemptPlan {
    pub(crate) fn create(
        args: &[OsString],
        source_cwd: &Path,
        root: &Path,
    ) -> Result<Self, String> {
        let source_cwd = std::path::absolute(source_cwd)
            .map_err(|error| format!("resolve source cwd {source_cwd:?}: {error}"))?;
        let source_cwd = normalize_lexical(&source_cwd);
        let root = std::path::absolute(root)
            .map_err(|error| format!("resolve attempt root {root:?}: {error}"))?;
        let root = normalize_lexical(&root);
        let excluded = root
            .parent()
            .and_then(Path::parent)
            .filter(|artifact| {
                artifact.starts_with(&source_cwd) && *artifact != source_cwd.as_path()
            })
            .map(Path::to_path_buf);
        if root.exists() {
            fs::remove_dir_all(&root)
                .map_err(|error| format!("clear attempt root {root:?}: {error}"))?;
        }
        let depth = max_parent_components(args).saturating_add(1);
        let mut cwd = root.join("work");
        for _ in 0..depth {
            cwd.push("d");
        }
        cwd.push("cwd");
        let tmp = root.join("tmp");
        fs::create_dir_all(&cwd).map_err(|error| format!("create attempt cwd {cwd:?}: {error}"))?;
        fs::create_dir_all(&tmp).map_err(|error| format!("create attempt tmp {tmp:?}: {error}"))?;
        let parsed = parse_outputs(args)?;
        let mut rewritten = args.to_vec();
        let mut redirected = Vec::new();
        let mut mutable = Vec::new();
        let mut export_stl = false;
        let mut consumed = HashSet::new();
        for output in &parsed {
            consumed.insert(output.value_index);
        }
        for (index, arg) in args.iter().enumerate() {
            let text = arg.to_string_lossy();
            let flag = text.split_once('=').map_or(text.as_ref(), |(flag, _)| flag);
            if flag == "--export-stl" {
                export_stl = true;
                consumed.insert(index);
            } else if flag == "--min-save" {
                consumed.insert(index);
            }
        }
        for (index, output) in parsed.iter().enumerate() {
            if output_path(output).is_none() {
                continue;
            }
            let MappedOutput {
                sandbox,
                canonical,
                mutable: mutable_relative,
                rewrite,
            } = map_output(output, index, &source_cwd, &cwd, &root)?;
            if rewrite && !output.flag.is_empty() {
                rewrite_output(output, &sandbox, &mut rewritten);
            }
            if let Some(relative) = mutable_relative {
                mutable.push(relative);
            } else {
                redirected.push(Redirected { sandbox, canonical });
            }
        }
        mutable.push(PathBuf::from("result.json"));
        mutable.push(PathBuf::from("00000.log"));
        if export_stl {
            mutable.push(PathBuf::from("stl"));
        }
        let mirror = mirror_dir(
            &source_cwd,
            &cwd,
            &mutable,
            Path::new(""),
            excluded.as_deref(),
        )?;
        mirror_escaping_inputs(args, &consumed, &source_cwd, &cwd, &root)?;
        if !redirected.is_empty() {
            fs::create_dir_all(root.join("redirected"))
                .map_err(|error| format!("create redirected output root: {error}"))?;
        }
        for mapping in &redirected {
            prepare_redirected(&mapping.sandbox, &mapping.canonical, excluded.as_deref())?;
        }
        Ok(Self {
            root,
            cwd,
            tmp,
            args: rewritten,
            source_cwd,
            excluded_artifact: excluded,
            mirror,
            redirected,
        })
    }

    pub(crate) fn materialize(self) -> Result<(), String> {
        promote_cwd(&self.source_cwd, &self.cwd, &self.mirror)?;
        let excluded_artifact = self.excluded_artifact;
        let mut redirected = self.redirected;
        redirected.sort_by_key(|mapping| mapping.canonical.components().count());
        for mapping in redirected {
            if fs::symlink_metadata(&mapping.sandbox).is_err() {
                continue;
            }
            if let Some(parent) = mapping.canonical.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("create canonical parent {parent:?}: {error}"))?;
            }
            let preserve_artifact = excluded_artifact.as_deref().filter(|artifact| {
                artifact.starts_with(&mapping.canonical) && *artifact != mapping.canonical.as_path()
            });
            if let Some(artifact) = preserve_artifact {
                replace_with_preserved_artifact(&mapping.sandbox, &mapping.canonical, artifact)?;
            } else {
                remove_path(&mapping.canonical)?;
                move_path(&mapping.sandbox, &mapping.canonical)?;
            }
        }
        Ok(())
    }
}

fn replace_with_preserved_artifact(
    sandbox: &Path,
    canonical: &Path,
    artifact: &Path,
) -> Result<(), String> {
    let parent = canonical
        .parent()
        .ok_or_else(|| format!("canonical output {canonical:?} has no parent"))?;
    let relative_artifact = artifact
        .strip_prefix(canonical)
        .map_err(|error| format!("artifact {artifact:?} outside {canonical:?}: {error}"))?;
    let relative_sandbox = sandbox
        .strip_prefix(artifact)
        .map_err(|error| format!("sandbox {sandbox:?} outside artifact {artifact:?}: {error}"))?;
    let holding = tempfile::Builder::new()
        .prefix(".materialize-artifact-")
        .tempdir_in(parent)
        .map_err(|error| format!("create artifact holding directory in {parent:?}: {error}"))?
        .keep();
    let preserved_artifact = holding.join("artifact");
    fs::rename(artifact, &preserved_artifact)
        .map_err(|error| format!("preserve artifact {artifact:?}: {error}"))?;
    let preserved_sandbox = preserved_artifact.join(relative_sandbox);
    let result = (|| -> Result<(), String> {
        remove_path(canonical)?;
        move_path(&preserved_sandbox, canonical)?;
        let restored = canonical.join(relative_artifact);
        if let Some(parent) = restored.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("restore artifact parent {parent:?}: {error}"))?;
        }
        fs::rename(&preserved_artifact, &restored)
            .map_err(|error| format!("restore artifact {restored:?}: {error}"))?;
        Ok(())
    })();
    if result.is_ok() {
        let _ = fs::remove_dir(&holding);
    }
    result
}

fn map_output(
    output: &ParsedOutput,
    index: usize,
    source_cwd: &Path,
    cwd: &Path,
    root: &Path,
) -> Result<MappedOutput, String> {
    let path = output_path(output).ok_or_else(|| format!("output {} has no path", output.flag))?;
    let absolute = Path::new(&output.value).is_absolute();
    let canonical = if absolute {
        normalize_lexical(&path)
    } else {
        normalize_lexical(&source_cwd.join(&path))
    };
    let inside = !absolute && canonical.starts_with(source_cwd);
    if !inside {
        let leaf = canonical
            .file_name()
            .ok_or_else(|| format!("output path {canonical:?} has no file name"))?;
        let sandbox = root
            .join("redirected")
            .join(format!("map-{index}"))
            .join(leaf);
        return Ok(MappedOutput {
            sandbox,
            canonical,
            mutable: None,
            rewrite: true,
        });
    }
    let relative = canonical
        .strip_prefix(source_cwd)
        .map_err(|_| format!("output {} escapes cwd", output.flag))?;
    if relative.as_os_str().is_empty() {
        return Err(format!(
            "output flag {} resolves to the working directory",
            output.flag
        ));
    }
    let sandbox = cwd.join(relative);
    let mutable = Some(relative.to_path_buf());
    Ok(MappedOutput {
        sandbox,
        canonical,
        mutable,
        rewrite: false,
    })
}

fn rewrite_output(output: &ParsedOutput, sandbox: &Path, rewritten: &mut [OsString]) {
    let value = sandbox.to_string_lossy().into_owned();
    let value = if output.inline {
        format!("{}={value}", output.flag)
    } else {
        value
    };
    rewritten[output.value_index] = OsString::from(value);
}

fn prepare_redirected(
    sandbox: &Path,
    canonical: &Path,
    excluded: Option<&Path>,
) -> Result<(), String> {
    let parent_exists = canonical.parent().is_some_and(Path::is_dir);
    let exists = fs::symlink_metadata(canonical).is_ok();
    if parent_exists || exists {
        ensure_parent(sandbox)?;
    }
    if exists {
        copy_baseline(canonical, sandbox, excluded)?;
    }
    Ok(())
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent)
        .map_err(|error| format!("create output sandbox parent {parent:?}: {error}"))
}

fn output_path(output: &ParsedOutput) -> Option<PathBuf> {
    match (output.flag.as_str(), output.value.as_str()) {
        ("--export-settings", "-") => None,
        ("--logfile", "") => None,
        _ => Some(PathBuf::from(&output.value)),
    }
}

fn parse_outputs(args: &[OsString]) -> Result<Vec<ParsedOutput>, String> {
    let mut outputs = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].to_string_lossy();
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, _)) if flag.starts_with('-') => (flag.to_owned(), true),
            _ => (arg.to_string(), false),
        };
        let recognized = matches!(
            flag.as_str(),
            "--outputdir"
                | "--export-stls"
                | "--export-3mf"
                | "--export-settings"
                | "--logfile"
                | "--dump-moves"
                | "--dump-color-change"
                | "--dump-move-dynamics"
        );
        if recognized {
            let (value, value_index) = if inline {
                let value = arg
                    .strip_prefix(&format!("{flag}="))
                    .unwrap_or_default()
                    .to_owned();
                (value, index)
            } else {
                let next = args
                    .get(index + 1)
                    .ok_or_else(|| format!("missing value for output flag {flag}"))?;
                index += 1;
                (next.to_string_lossy().into_owned(), index)
            };
            outputs.push(ParsedOutput {
                flag,
                value,
                value_index,
                inline,
            });
        } else if matches!(flag.as_str(), "--export-stl" | "--min-save") {
            // No-path output modifiers; handled by caller scanning the arguments.
        } else if matches!(
            flag.as_str(),
            "--output" | "-o" | "--pipe" | "--export-statistics" | "--export-slicedata"
        ) || flag.starts_with("--export-")
            || flag.starts_with("--dump-")
        {
            return Err(format!(
                "unsupported output flag {flag} in native attempt arguments"
            ));
        }
        index += 1;
    }
    Ok(outputs)
}

fn max_parent_components(args: &[OsString]) -> usize {
    args.iter()
        .map(|arg| {
            arg.to_string_lossy()
                .split(';')
                .map(|piece| {
                    piece
                        .split(['/', '\\'])
                        .filter(|component| *component == "..")
                        .count()
                })
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}
