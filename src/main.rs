use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROJECT_DIR: &str = ".";
const BACKUP_DIR: &str = "game/images_backup";
const RENPY_CMD: &str = "/mnt/2tb-ssd/renpy-sdk/renpy.sh";
const WEBP_QUALITY: u8 = 75;
const WEBP_LOSSLESS: bool = false;

struct BackupGuard {
    images_dir: PathBuf,
    backup_dir: PathBuf,
}

impl Drop for BackupGuard {
    fn drop(&mut self) {
        if self.backup_dir.exists() {
            println!("\n[RESTORE] Restoring original images from backup...");

            if self.images_dir.exists()
                && let Err(e) = fs::remove_dir_all(&self.images_dir)
            {
                eprintln!("Warning: Failed to remove compressed dir: {}", e);
            }

            if let Err(e) = fs::rename(&self.backup_dir, &self.images_dir) {
                eprintln!(
                    "CRITICAL: Failed to restore backup! Backup is safe at {:?}. Error: {}",
                    self.backup_dir, e
                );
            } else {
                println!("[RESTORE] Successfully restored original images.");
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project_dir = Path::new(PROJECT_DIR);
    let images_dir = project_dir.join("game").join("images");
    let backup_dir = project_dir.join(BACKUP_DIR);

    if !images_dir.exists() {
        eprintln!("Error: Images directory {:?} does not exist.", images_dir);
        std::process::exit(1);
    }

    if backup_dir.exists() {
        fs::remove_dir_all(&backup_dir)?;
    }

    println!("[BACKUP] Backing up {:?} to {:?}", images_dir, backup_dir);
    copy_dir_all(&images_dir, &backup_dir)?;

    let _guard = BackupGuard {
        images_dir: images_dir.clone(),
        backup_dir: backup_dir.clone(),
    };

    println!("[COMPRESS] Aggressively compressing images to WebP...");
    compress_images_in_dir(&images_dir)?;

    println!("[BUILD] Starting Ren'Py Android build...");
    build_android_game(project_dir)?;

    println!("[COMPLETE] Build pipeline finished.");
    Ok(())
}

fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> std::io::Result<()> {
    fs::create_dir_all(&dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.as_ref().join(entry.file_name());

        if ty.is_dir() {
            copy_dir_all(entry.path(), dst_path)?;
        } else {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn compress_images_in_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                compress_images_in_dir(&path)?;
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let ext_lower = ext.to_lowercase();

                if ext_lower == "png" || ext_lower == "jpg" || ext_lower == "jpeg" {
                    let mut webp_path = path.clone();
                    webp_path.set_extension("webp");

                    let mut cmd = Command::new("ffmpeg");
                    cmd.args(["-y", "-i"]).arg(&path).args(["-c:v", "libwebp"]);

                    if WEBP_LOSSLESS {
                        cmd.args(["-lossless", "1"]);
                    } else {
                        cmd.args(["-q:v", &format!("{WEBP_QUALITY}")]);
                    }

                    cmd.arg(&webp_path)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null());

                    let status = cmd.status()?;

                    if status.success() {
                        fs::remove_file(&path)?;
                    } else {
                        eprintln!("Warning: Failed to compress {:?}", path);
                    }
                }
            }
        }
    }
    Ok(())
}

fn build_android_game(project_dir: &Path) -> std::io::Result<()> {
    let renpy_cmd = RENPY_CMD;

    let status = Command::new(renpy_cmd)
        .arg("launcher")
        .arg("android_build")
        .arg(project_dir)
        .status()?;

    if !status.success() {
        eprintln!("Ren'Py build returned an error code: {}", status);
    }

    Ok(())
}
