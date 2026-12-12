use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_REPO: &str = "emirfaruktopal/termate";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn configured_repo() -> String {
    env::var("TERMATE_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_REPO.to_string())
}

pub fn binary_name() -> &'static str {
    if cfg!(windows) {
        "termate.exe"
    } else {
        "termate"
    }
}

pub fn normalize_tag(tag: &str) -> String {
    let trimmed = tag.trim();
    if trimmed.starts_with('v') || trimmed.starts_with('V') {
        format!("v{}", &trimmed[1..])
    } else {
        format!("v{trimmed}")
    }
}

pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let (_, after) = url.split_once("/releases/tag/")?;
    let tag = after
        .split(['?', '#', '/'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(tag.to_string())
}

pub fn parse_sha256_for_file(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let cleaned_file = file_part.trim_start_matches('*');
        if cleaned_file == filename
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn current_target_triple() -> Result<&'static str, String> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        (os, arch) => Err(format!("Desteklenmeyen platform: {os}/{arch}")),
    }
}

pub fn archive_filename(target: &str) -> String {
    if target.contains("windows") {
        format!("termate-{target}.zip")
    } else {
        format!("termate-{target}.tar.gz")
    }
}

pub fn default_install_dir() -> Result<PathBuf, String> {
    if let Ok(custom) = env::var("TERMATE_INSTALL_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    if cfg!(windows) {
        let base = dirs::data_local_dir()
            .ok_or_else(|| "LOCALAPPDATA dizini bulunamadı".to_string())?;
        Ok(base.join("termate").join("bin"))
    } else {
        let home = dirs::home_dir().ok_or_else(|| "Ev dizini (HOME) bulunamadı".to_string())?;
        Ok(home.join(".local").join("bin"))
    }
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        let path = env::temp_dir().join(format!("{prefix}-{pid}-{nanos}"));
        fs::create_dir_all(&path)
            .map_err(|e| format!("Geçici dizin oluşturulamadı ({}): {e}", path.display()))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn fetch_latest_tag(repo: &str) -> Result<String, String> {
    let latest_url = format!("https://github.com/{repo}/releases/latest");
    let effective_url = resolve_redirect_url(&latest_url)?;
    extract_tag_from_release_url(&effective_url).ok_or_else(|| {
        format!(
            "Son sürüm etiketi çözümlenemedi (yönlendirilen adres: {effective_url}). Henüz release yayınlanmamış olabilir."
        )
    })
}

fn resolve_redirect_url(url: &str) -> Result<String, String> {
    let curl_cmd = if cfg!(windows) { "curl.exe" } else { "curl" };
    if let Ok(out) = Command::new(curl_cmd)
        .args([
            "-fsSLI",
            "--max-time",
            "6",
            "-o",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
            "-w",
            "%{url_effective}",
            url,
        ])
        .output()
    {
        if out.status.success() {
            let resolved = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !resolved.is_empty() {
                return Ok(resolved);
            }
        }
    }

    #[cfg(not(windows))]
    if let Ok(out) = Command::new("wget")
        .args(["--spider", "--max-redirect=5", "-S", url])
        .output()
    {
        let stderr = String::from_utf8_lossy(&out.stderr);
        for line in stderr.lines().rev() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("Location:")
                .or_else(|| trimmed.strip_prefix("location:"))
            {
                let candidate = rest.split_whitespace().next().unwrap_or("");
                if candidate.contains("/releases/tag/") {
                    return Ok(candidate.to_string());
                }
            }
        }
    }

    #[cfg(windows)]
    if let Ok(out) = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Invoke-WebRequest -UseBasicParsing -Uri '{url}').BaseResponse.ResponseUri.AbsoluteUri"),
        ])
        .output()
    {
        if out.status.success() {
            let resolved = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !resolved.is_empty() {
                return Ok(resolved);
            }
        }
    }

    Err("GitHub üzerinden son sürüm bilgisi alınamadı (curl/wget bulunamadı veya ağ erişimi yok).".to_string())
}

pub fn check_for_update() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    if env::var("TERMATE_NO_UPDATE_CHECK").ok().as_deref() == Some("1") {
        return None;
    }
    let repo = configured_repo();
    let latest = fetch_latest_tag(&repo).ok()?;
    if is_newer_version(CURRENT_VERSION, &latest) {
        Some(normalize_tag(&latest))
    } else {
        None
    }
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    let curl_cmd = if cfg!(windows) { "curl.exe" } else { "curl" };
    if let Ok(out) = Command::new(curl_cmd)
        .args(["-fsSL", "--max-time", "60", url, "-o"])
        .arg(dest)
        .output()
    {
        if out.status.success() {
            return Ok(());
        }
    }

    #[cfg(not(windows))]
    if let Ok(out) = Command::new("wget")
        .args(["-qO"])
        .arg(dest)
        .arg(url)
        .output()
    {
        if out.status.success() {
            return Ok(());
        }
    }

    #[cfg(windows)]
    if let Ok(out) = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
                url,
                dest.display()
            ),
        ])
        .output()
    {
        if out.status.success() {
            return Ok(());
        }
    }

    Err(format!("Dosya indirilemedi: {url}"))
}

fn compute_sha256(path: &Path) -> Result<Option<String>, String> {
    #[cfg(not(windows))]
    {
        if let Ok(out) = Command::new("sha256sum").arg(path).output() {
            if out.status.success() {
                let hash = String::from_utf8_lossy(&out.stdout)
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if hash.len() == 64 {
                    return Ok(Some(hash));
                }
            }
        }
        if let Ok(out) = Command::new("shasum").args(["-a", "256"]).arg(path).output() {
            if out.status.success() {
                let hash = String::from_utf8_lossy(&out.stdout)
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if hash.len() == 64 {
                    return Ok(Some(hash));
                }
            }
        }
        Ok(None)
    }

    #[cfg(windows)]
    {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-FileHash -Algorithm SHA256 '{}').Hash", path.display()),
            ])
            .output();
        if let Ok(out) = out {
            if out.status.success() {
                let hash = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .to_ascii_lowercase();
                if hash.len() == 64 {
                    return Ok(Some(hash));
                }
            }
        }
        Ok(None)
    }
}

fn extract_binary(archive_path: &Path, extract_dir: &Path) -> Result<PathBuf, String> {
    #[cfg(not(windows))]
    {
        let out = Command::new("tar")
            .args(["-xzf"])
            .arg(archive_path)
            .arg("-C")
            .arg(extract_dir)
            .output()
            .map_err(|e| format!("tar çalıştırılamadı: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Arşiv açılamadı: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }

    #[cfg(windows)]
    {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                    archive_path.display(),
                    extract_dir.display()
                ),
            ])
            .output()
            .map_err(|e| format!("Expand-Archive çalıştırılamadı: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Zip arşivi açılamadı: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }

    let candidate = extract_dir.join(binary_name());
    if candidate.is_file() {
        return Ok(candidate);
    }
    Err(format!(
        "Arşiv içinde '{}' bulunamadı.",
        binary_name()
    ))
}

fn install_binary_atomic(src: &Path, dest: &Path) -> Result<(), String> {
    if let (Ok(c_src), Ok(c_dest)) = (fs::canonicalize(src), fs::canonicalize(dest)) {
        if c_src == c_dest {
            return Ok(());
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Hedef dizin oluşturulamadı ({}): {e}", parent.display()))?;
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let staged = dest.with_extension(format!("tmp-{}-{nanos}", std::process::id()));
        fs::copy(src, &staged)
            .map_err(|e| format!("İkili dosya kopyalanamadı ({}): {e}", staged.display()))?;
        let mut perms = fs::metadata(&staged)
            .map_err(|e| format!("Dosya izinleri okunamadı: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staged, perms)
            .map_err(|e| format!("Çalıştırma izni verilemedi: {e}"))?;
        fs::rename(&staged, dest).map_err(|e| {
            let _ = fs::remove_file(&staged);
            format!("Hedef dosya güncellenemedi ({}): {e}", dest.display())
        })?;
        Ok(())
    }

    #[cfg(windows)]
    {
        if dest.exists() {
            let backup = dest.with_extension("exe.old");
            let _ = fs::remove_file(&backup);
            fs::rename(dest, &backup)
                .map_err(|e| format!("Mevcut exe taşınamadı ({}): {e}", dest.display()))?;
        }
        fs::copy(src, dest)
            .map_err(|e| format!("Yeni exe kopyalanamadı ({}): {e}", dest.display()))?;
        Ok(())
    }
}

pub fn perform_self_update(force: bool) -> Result<String, String> {
    let repo = configured_repo();
    let latest_raw = fetch_latest_tag(&repo)?;
    let latest = normalize_tag(&latest_raw);

    if !force && !is_newer_version(CURRENT_VERSION, &latest) {
        return Ok(format!(
            "termate v{CURRENT_VERSION} zaten güncel (son sürüm: {latest})."
        ));
    }

    let target = current_target_triple()?;
    let archive_name = archive_filename(target);
    let base_url = format!("https://github.com/{repo}/releases/download/{latest_raw}");
    let archive_url = format!("{base_url}/{archive_name}");
    let sums_url = format!("{base_url}/SHA256SUMS.txt");

    let tmp = TempDirGuard::new("termate-update")?;
    let archive_path = tmp.path().join(&archive_name);
    let sums_path = tmp.path().join("SHA256SUMS.txt");

    download_file(&archive_url, &archive_path)?;
    if download_file(&sums_url, &sums_path).is_ok() {
        if let Ok(sums_text) = fs::read_to_string(&sums_path) {
            if let Some(expected) = parse_sha256_for_file(&sums_text, &archive_name) {
                if let Some(actual) = compute_sha256(&archive_path)? {
                    if actual != expected {
                        return Err(format!(
                            "SHA256 doğrulaması başarısız! Beklenen: {expected}, Gelen: {actual}"
                        ));
                    }
                }
            }
        }
    }

    let extract_dir = tmp.path().join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Açma dizini oluşturulamadı: {e}"))?;
    let new_bin = extract_binary(&archive_path, &extract_dir)?;

    let current_exe = env::current_exe()
        .map_err(|e| format!("Mevcut çalıştırılabilir dosya yolu alınamadı: {e}"))?;
    install_binary_atomic(&new_bin, &current_exe)?;

    Ok(format!(
        "termate {latest} sürümüne güncellendi (eski: v{CURRENT_VERSION}, konum: {}).",
        current_exe.display()
    ))
}

fn dir_in_path(dir: &Path) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    let canon_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    env::split_paths(&path_var).any(|p| {
        let canon_p = fs::canonicalize(&p).unwrap_or(p);
        canon_p == canon_dir
    })
}

pub fn perform_install(dest_dir: Option<PathBuf>) -> Result<String, String> {
    let current_exe = env::current_exe()
        .map_err(|e| format!("Mevcut ikili dosya yolu alınamadı: {e}"))?;
    let dir = match dest_dir {
        Some(d) => d,
        None => default_install_dir()?,
    };
    let dest = dir.join(binary_name());
    install_binary_atomic(&current_exe, &dest)?;

    let mut out = format!("termate kuruldu: {}", dest.display());
    if !dir_in_path(&dir) {
        if cfg!(windows) {
            out.push_str(&format!(
                "\nNot: '{}' PATH içinde değil. Kullanıcı PATH ortam değişkenine ekleyin.",
                dir.display()
            ));
        } else {
            out.push_str(&format!(
                "\nNot: '{}' PATH içinde değil. Eklemek için:\n  export PATH=\"{}:$PATH\"",
                dir.display(),
                dir.display()
            ));
        }
    }
    Ok(out)
}

fn push_unique_path(list: &mut Vec<PathBuf>, candidate: PathBuf) {
    let canon = fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
    let exists_already = list
        .iter()
        .any(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canon);
    if !exists_already {
        list.push(candidate);
    }
}

pub fn perform_uninstall(yes: bool, purge: bool) -> Result<String, String> {
    let mut bin_targets = Vec::new();

    if let Ok(default_dir) = default_install_dir() {
        let default_bin = default_dir.join(binary_name());
        if default_bin.exists() {
            push_unique_path(&mut bin_targets, default_bin);
        }
    }

    if let Ok(cur) = env::current_exe() {
        let is_termate_bin = cur
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|name| name == binary_name() || name.starts_with("termate"));
        if is_termate_bin && cur.exists() {
            push_unique_path(&mut bin_targets, cur);
        }
    }

    let mut dir_targets = Vec::new();
    if purge {
        if let Some(cfg) = dirs::config_dir() {
            let p = cfg.join("termate");
            if p.exists() {
                push_unique_path(&mut dir_targets, p);
            }
        }
        if let Some(data) = dirs::data_local_dir() {
            let p = data.join("termate");
            if p.exists() {
                push_unique_path(&mut dir_targets, p);
            }
        }
    }

    if bin_targets.is_empty() && dir_targets.is_empty() {
        return Ok("Kaldırılacak termate kurulumu veya verisi bulunamadı.".to_string());
    }

    if !yes {
        println!("Aşağıdaki öğeler kaldırılacak:");
        for b in &bin_targets {
            println!("  - {}", b.display());
        }
        for d in &dir_targets {
            println!("  - {} (dizin)", d.display());
        }
        print!("Devam etmek istiyor musunuz? [e/H]: ");
        let _ = io::stdout().flush();
        let mut answer = String::new();
        io::stdin()
            .lock()
            .read_line(&mut answer)
            .map_err(|e| format!("Kullanıcı yanıtı okunamadı: {e}"))?;
        let norm = answer.trim().to_ascii_lowercase();
        if !matches!(norm.as_str(), "e" | "evet" | "y" | "yes") {
            return Ok("Kaldırma işlemi iptal edildi.".to_string());
        }
    }

    let mut removed = Vec::new();
    let cur_exe = env::current_exe().ok();
    for bin in bin_targets {
        #[cfg(windows)]
        {
            let is_running = cur_exe.as_ref().is_some_and(|c| c == &bin);
            if is_running {
                let _ = Command::new("cmd")
                    .args([
                        "/C",
                        &format!("ping 127.0.0.1 -n 2 > NUL & del /F /Q \"{}\"", bin.display()),
                    ])
                    .spawn();
                removed.push(format!("{} (çıkışta silinecek)", bin.display()));
                continue;
            }
        }
        let _ = &cur_exe;
        fs::remove_file(&bin)
            .map_err(|e| format!("Dosya silinemedi ({}): {e}", bin.display()))?;
        removed.push(bin.display().to_string());
    }

    for dir in dir_targets {
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|e| format!("Dizin silinemedi ({}): {e}", dir.display()))?;
            removed.push(format!("{} (dizin)", dir.display()));
        }
    }

    Ok(format!("termate kaldırıldı:\n  - {}", removed.join("\n  - ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver("v0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("1.2.3-beta.1"), Some((1, 2, 3)));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("v0.1.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
    }

    #[test]
    fn extracts_tag_from_github_release_redirect_url() {
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/emirfaruktopal/termate/releases/tag/v0.2.0"
            ),
            Some("v0.2.0".to_string())
        );
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/emirfaruktopal/termate/releases/tag/v1.0.0?foo=bar"
            ),
            Some("v1.0.0".to_string())
        );
        assert_eq!(
            extract_tag_from_release_url("https://github.com/emirfaruktopal/termate/releases"),
            None
        );
    }

    #[test]
    fn parses_sha256sums_lines() {
        let sample = "\
34519b992a726466f01daa6846bb95fc9b7528c2544f00000000000000000001  termate-x86_64-unknown-linux-gnu.tar.gz
51a9d66d8d50b3f9534729d00000000000000000000000000000000000000002 *termate-x86_64-pc-windows-msvc.zip
";
        assert_eq!(
            parse_sha256_for_file(sample, "termate-x86_64-unknown-linux-gnu.tar.gz"),
            Some("34519b992a726466f01daa6846bb95fc9b7528c2544f00000000000000000001".to_string())
        );
        assert_eq!(
            parse_sha256_for_file(sample, "termate-x86_64-pc-windows-msvc.zip"),
            Some("51a9d66d8d50b3f9534729d00000000000000000000000000000000000000002".to_string())
        );
        assert_eq!(parse_sha256_for_file(sample, "missing.tar.gz"), None);
    }

    #[test]
    fn install_copies_binary_to_custom_dir() {
        let tmp = TempDirGuard::new("termate-install-test").unwrap();
        let src = tmp.path().join("src-bin");
        fs::write(&src, b"dummy-binary").unwrap();
        let dest = tmp.path().join("bin").join("termate");
        install_binary_atomic(&src, &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"dummy-binary");
    }
}
