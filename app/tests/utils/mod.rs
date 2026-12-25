#![allow(dead_code)]
use assert_cmd::{Command, assert::Assert};
use std::io::Result;
use std::ops::{Deref, DerefMut};
use std::{
    fs::{File, create_dir},
    path::Path,
};
use tempfile::TempDir;

// re-export for all modules to share
use std::path::PathBuf;

/// `etch` with its state and backups in a temporary directory that is deleted
/// when this value drops.
pub(crate) struct Etch {
    cmd: Command,
    _data: TempDir,
}

/// The only way a test may launch `etch`: without these overrides `apply`
/// writes the operator's real `~/.local/share/etch`. A test that reads the state
/// back sets the variable again with its own directory.
pub(crate) fn etch() -> Etch {
    let data = TempDir::new().unwrap();
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("etch"));
    cmd.env("ETCH_STATE_DIR", data.path().join("state"))
        .env("ETCH_STASH_DIR", data.path().join("backups"));
    Etch { cmd, _data: data }
}

impl Deref for Etch {
    type Target = Command;

    fn deref(&self) -> &Command {
        &self.cmd
    }
}

impl DerefMut for Etch {
    fn deref_mut(&mut self) -> &mut Command {
        &mut self.cmd
    }
}

pub(crate) struct Dir {
    cwd: PathBuf,
    env: String,
}

impl Dir {
    pub fn run(self, cli: &'static str) -> Assert {
        let mut etch = etch();

        etch.current_dir(self.cwd);

        let args = cli.split(' ').collect::<Vec<_>>();
        etch.args(args);

        etch.assert()
    }

    pub fn env<S: Into<String>>(mut self, env: S) -> Dir {
        self.env = env.into();

        self
    }
}

pub(crate) fn run(cli: &'static str) -> Assert {
    cd(PathBuf::from("./")).run(cli)
}

pub(crate) fn cd(path: PathBuf) -> Dir {
    if !path.exists() {
        panic!("could not 'cd' into non-existing file: {path:?}");
    }

    Dir {
        cwd: path,
        env: "".into(),
    }
}

pub(crate) enum Entry {
    Dir { name: String, entries: Vec<Entry> },
    File { name: String, content: String },
}

impl Entry {
    pub(crate) fn create_in(self, parent: &Path) -> Result<()> {
        match self {
            Entry::Dir { name, entries } => {
                let new_dir = parent.join(name);
                create_dir(new_dir.clone())?;
                for entry in entries {
                    entry.create_in(&new_dir)?;
                }
            }
            Entry::File { name, content } => {
                use std::io::Write;
                let new_path = parent.join(name);
                let mut f = File::create(new_path)?;
                f.write_all(&content.into_bytes()[..])?;
            }
        }
        Ok(())
    }
}

pub(crate) fn f<I>(name: &'static str, s: I) -> Entry
where
    I: Into<String>,
{
    Entry::File {
        name: name.into(),
        content: s.into(),
    }
}

pub(crate) fn dir(name: &'static str, entries: Vec<Entry>) -> Entry {
    Entry::Dir {
        name: name.into(),
        entries,
    }
}
