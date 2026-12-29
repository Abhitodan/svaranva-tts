//! A folder that notebook 09 has exported. Its manifest knows the checksum of every file.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub struct Folder {
    path: PathBuf,
    manifest: Value,
}

impl Folder {
    pub fn open(path: &Path) -> Result<Self> {
        let manifest = fs::read(path.join("manifest.json")).with_context(|| format!("there is no exported voice in {}", path.display()))?;
        Ok(Self { path: path.to_owned(), manifest: serde_json::from_slice(&manifest)? })
    }

    pub fn has(&self, name: &str) -> bool {
        self.manifest["files"].get(name).is_some()
    }

    /// Refuses a file that is not the one its manifest describes.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let content = fs::read(self.path.join(name)).with_context(|| format!("cannot read {name} in {}", self.path.display()))?;
        let found: String = Sha256::digest(&content).iter().map(|b| format!("{b:02x}")).collect();
        ensure!(self.manifest["files"][name]["sha256"] == found.as_str(), "{name} is damaged or belongs to another voice");
        Ok(content)
    }
}
