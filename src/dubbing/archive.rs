// Release archives are hash checked before unpacking. Publish a complete
// folder atomically so a live model switch cannot see a partial install.
pub(super) struct Archive {
    pub(super) label: &'static str,
    details: &'static str,
    pub(super) languages: &'static str,
    folder: &'static str,
    pub(super) file: &'static str,
    download: Model,
    files: &'static [(&'static str, u64, &'static str)],
}

impl Archive {
    pub(super) fn supports(&self, tag: &str) -> bool {
        let code = language_code(tag);
        self.languages == "*" || self.languages.split_whitespace().any(|s| s == code)
    }

    fn check(&self, path: &Path) -> bool {
        self.files.iter().all(|&(name, bytes, sha256)| {
            Model {
                name,
                bytes,
                sha256,
                url: self.download.url,
            }
            .matches(&path.join(name))
        }) && (!self.folder.starts_with("vits-") || path.join("espeak-ng-data/phondata").is_file())
    }

    fn base(&self) -> Result<PathBuf, String> {
        #[cfg(test)]
        if let Some(dir) = std::env::var_os("VT_TEST_OFFLINE_MODELS") {
            return Ok(PathBuf::from(dir));
        }
        Ok(cache_dir()?.join("offline"))
    }

    pub(super) fn ready(&self) -> Result<PathBuf, String> {
        let dir = self.base()?.join(self.folder);
        if self.check(&dir) {
            Ok(dir)
        } else {
            Err(format!(
                "{} unavailable. Save to download or repair.",
                self.label
            ))
        }
    }

    fn install(&self) -> Result<PathBuf, String> {
        let root = self.base()?;
        let _lock = lock(&root)?;
        if let Ok(dir) = self.ready() {
            return Ok(dir);
        }
        let path = ensure_cached(&root, &self.download, None)?;
        report(format!("Preparing {}…", self.label));
        let unpack = || -> io::Result<PathBuf> {
            let temp = tempfile::tempdir_in(&root)?;
            let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(File::open(&path)?));
            for entry in archive.entries()? {
                let mut entry = entry?;
                if entry.header().entry_type().is_file() && !entry.unpack_in(temp.path())? {
                    return Err(io::Error::other("Unexpected model path"));
                }
            }
            let staged = temp.path().join(self.folder);
            if !self.check(&staged) {
                return Err(io::Error::other("Model contents failed verification"));
            }
            let dest = root.join(self.folder);
            if dest.exists() {
                fs::rename(&dest, temp.path().join("old"))?;
            }
            fs::rename(staged, &dest)?;
            Ok(dest)
        };
        let result = unpack().map_err(|e| format!("{}: {e}", self.label))?;
        let _ = fs::remove_file(path);
        Ok(result)
    }
}
