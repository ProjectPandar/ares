use std::path::PathBuf;

pub(super) fn settings_backup_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    #[cfg(target_os = "linux")]
    let uid = unsafe { libc::getuid() };
    #[cfg(not(target_os = "linux"))]
    let uid = 0;
    path.push(format!("orcaslicer_{uid}"));
    path.push("orcaslicer_model");
    #[cfg(target_os = "linux")]
    let (day, month, mday, hour, minute, second) = {
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        let ok = unsafe { !libc::localtime_r(&now, &mut tm).is_null() };
        if ok {
            (
                DAYS.get(tm.tm_wday as usize).copied().unwrap_or("Sun"),
                MONTHS.get(tm.tm_mon as usize).copied().unwrap_or("Jan"),
                tm.tm_mday,
                tm.tm_hour,
                tm.tm_min,
                tm.tm_sec,
            )
        } else {
            ("Sun", "Jan", 1, 0, 0, 0)
        }
    };
    #[cfg(not(target_os = "linux"))]
    let (day, month, mday, hour, minute, second) = ("Sun", "Jan", 1, 0, 0, 0);
    path.push(format!("{day}_{month}_{mday:02}"));
    path.push(format!(
        "{hour:02}_{minute:02}_{second:02}#{}#3",
        std::process::id()
    ));
    path.push("_temp_3.config");
    path
}
