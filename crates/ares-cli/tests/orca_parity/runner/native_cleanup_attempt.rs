use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

#[path = "native_cleanup_attempt_args.rs"]
mod args_helpers;
#[path = "native_cleanup_attempt_fs.rs"]
mod fs_helpers;
#[path = "native_cleanup_attempt_redirect.rs"]
mod redirect_helpers;
use args_helpers::{option_value_path_pieces, rewrite_input_paths};
use fs_helpers::{
    MirrorContext, MirrorMap, copy_baseline, mirror_dir, mirror_escaping_option_inputs,
    normalize_lexical, promote_cwd,
};
use redirect_helpers::promote_redirected;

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
        for arg in args {
            let text = arg.to_string_lossy();
            let flag = text.split_once('=').map_or(text.as_ref(), |(flag, _)| flag);
            if flag == "--export-stl" {
                export_stl = true;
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
        let output_flags: HashSet<&str> =
            parsed.iter().map(|output| output.flag.as_str()).collect();
        let output_value_indices: HashSet<usize> = parsed
            .iter()
            .filter(|output| !output.inline)
            .map(|output| output.value_index)
            .collect();
        let read_only_inputs =
            rewrite_input_paths(args, &source_cwd, &output_value_indices, &mut rewritten);
        let mirror = {
            let context = MirrorContext {
                mutable: &mutable,
                read_only_inputs: &read_only_inputs,
                excluded: excluded.as_deref(),
            };
            mirror_dir(&source_cwd, &cwd, Path::new(""), &context)?
        };
        let option_pieces = option_value_path_pieces(args, &output_flags, &output_value_indices);
        mirror_escaping_option_inputs(
            &option_pieces,
            &source_cwd,
            &cwd,
            &root,
            excluded.as_deref(),
        )?;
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

    pub(crate) fn direct(cwd: &Path, root: &Path, args: Vec<OsString>) -> Result<Self, String> {
        let source_cwd = std::path::absolute(cwd)
            .map_err(|error| format!("resolve direct cwd {cwd:?}: {error}"))?;
        let source_cwd = normalize_lexical(&source_cwd);
        let root = std::path::absolute(root)
            .map_err(|error| format!("resolve direct root {root:?}: {error}"))?;
        let root = normalize_lexical(&root);
        let tmp = root.join("tmp");
        fs::create_dir_all(&tmp).map_err(|error| format!("create direct tmp {tmp:?}: {error}"))?;
        Ok(Self {
            root,
            cwd: source_cwd.clone(),
            tmp,
            args,
            source_cwd,
            excluded_artifact: None,
            mirror: MirrorMap::new(),
            redirected: Vec::new(),
        })
    }

    pub(crate) fn materialize(self) -> Result<(), String> {
        promote_cwd(&self.source_cwd, &self.cwd, &self.mirror)?;
        let excluded_artifact = self.excluded_artifact;
        let mut redirected = self.redirected;
        redirected.sort_by_key(|mapping| mapping.canonical.components().count());
        for mapping in redirected {
            if let Some(parent) = mapping.canonical.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("create canonical parent {parent:?}: {error}"))?;
            }
            promote_redirected(
                &mapping.canonical,
                &mapping.sandbox,
                excluded_artifact.as_deref(),
            )?;
        }
        Ok(())
    }
}

fn map_output(
    output: &ParsedOutput,
    index: usize,
    source_cwd: &Path,
    cwd: &Path,
    root: &Path,
) -> Result<MappedOutput, String> {
    let path = output_path(output).ok_or_else(|| format!("output {} has no path", output.flag))?;
    if output.value.is_empty() {
        return Err(format!(
            "output flag {} resolves to the working directory",
            output.flag
        ));
    }
    let absolute = Path::new(&output.value).is_absolute();
    let canonical = if absolute {
        normalize_lexical(&path)
    } else {
        normalize_lexical(&source_cwd.join(&path))
    };
    if canonical == source_cwd {
        return Ok(MappedOutput {
            sandbox: cwd.to_path_buf(),
            canonical,
            mutable: Some(PathBuf::new()),
            rewrite: absolute,
        });
    }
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
                | "--export-obj"
                | "--export-amf"
                | "--export-slicedata"
                | "--export-settings"
                | "--logfile"
                | "--dump-moves"
                | "--dump-color-change"
                | "--dump-move-dynamics"
        );
        if recognized {
            let (value, value_index, inline) = if inline {
                let value = arg
                    .strip_prefix(&format!("{flag}="))
                    .unwrap_or_default()
                    .to_owned();
                if value.is_empty() {
                    let Some(next) = args.get(index + 1) else {
                        index += 1;
                        continue;
                    };
                    index += 1;
                    (next.to_string_lossy().into_owned(), index, false)
                } else {
                    (value, index, true)
                }
            } else {
                let Some(next) = args.get(index + 1) else {
                    index += 1;
                    continue;
                };
                index += 1;
                (next.to_string_lossy().into_owned(), index, false)
            };
            outputs.push(ParsedOutput {
                flag,
                value,
                value_index,
                inline,
            });
        } else if matches!(
            flag.as_str(),
            "--export-stl" | "--min-save" | "--export-statistics"
        ) {
            // No-path output modifiers; handled by caller scanning the arguments.
        } else if matches!(flag.as_str(), "--output" | "-o" | "--pipe")
            || flag.starts_with("--export-")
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
                    let path = piece
                        .strip_prefix("--")
                        .and_then(|rest| rest.split_once('=').map(|(_, value)| value))
                        .unwrap_or(piece);
                    path.split(['/', '\\'])
                        .filter(|component| *component == "..")
                        .count()
                })
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}
