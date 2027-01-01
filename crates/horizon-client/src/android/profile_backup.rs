//! World and profile backups kept in the Reports folder.
use horizon_client::launcher_logic::{backup_profile, restore_profile};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

/// Backs up the profile into Reports, or restores its newest backup.
pub fn profile_backup(
    reports: &Path,
    profile_root: &Path,
    profile: u32,
    restore: bool,
) -> Result<String, String> {
    use horizon_client::launcher_logic::{backup_profile, restore_profile};
    let prefix = format!("horizon-backup-p{profile}-");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    if !restore {
        let name = format!("{prefix}{stamp}.zip");
        let files = backup_profile(profile_root, &reports.join(&name))?;
        return Ok(format!("Saved {files} files as {name} in Reports."));
    }
    let newest = fs::read_dir(reports)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with(&prefix) && n.ends_with(".zip")
            })
        })
        .max()
        .ok_or("No backup of this profile yet")?;
    let files = restore_profile(&newest, profile_root, stamp)?;
    Ok(format!("Restored {files} files. Earlier folders were kept."))
}
