use super::{FileAction, FileActionConfig};
use super::{default_chmod, from_octal};
#[cfg(unix)]
use crate::atoms::file::Chown;
use crate::atoms::file::Decrypt;
use crate::manifests::Manifest;
use crate::steps::Step;
use crate::tera_functions::{register_functions, render};
use crate::{actions::Action, contexts::to_tera};
use anyhow::anyhow;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tera::Tera;

#[derive(JsonSchema, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCopy {
    #[serde(alias = "source")]
    pub from: String,

    #[serde(alias = "target")]
    pub to: String,

    #[serde(default = "default_chmod", deserialize_with = "from_octal")]
    pub chmod: u32,

    #[serde(default = "default_template")]
    pub template: bool,

    pub passphrase: Option<String>,

    #[serde(rename = "owned_by_user")]
    pub owner_user: Option<String>,

    #[serde(rename = "owned_by_group")]
    pub owner_group: Option<String>,

    #[serde(flatten)]
    pub config: FileActionConfig,
}

fn default_template() -> bool {
    false
}

impl FileCopy {}

impl FileAction for FileCopy {
    fn file_action_config(&self) -> &FileActionConfig {
        &self.config
    }
}

impl Action for FileCopy {
    fn summarize(&self) -> String {
        format!("Copy file from {} to {}", self.from, self.to)
    }

    fn state_key(&self) -> String {
        self.to.clone()
    }

    fn plan(
        &self,
        manifest: &Manifest,
        context: &crate::contexts::Contexts,
    ) -> anyhow::Result<Vec<Step>> {
        let contents = match self.load(manifest, &self.from) {
            Ok(contents) => {
                if self.template {
                    let mut tera = Tera::default();
                    register_functions(&mut tera);

                    let content_as_str = std::str::from_utf8(&contents)?;

                    render(&tera, content_as_str, &to_tera(context))
                        .map_err(|err| {
                            anyhow!("Failed to render contents for FileCopy action: {err}")
                        })?
                        .into_bytes()
                } else {
                    contents
                }
            }
            Err(err) => {
                return Err(anyhow!("Failed to get contents for FileCopy action: {err}"));
            }
        };

        use crate::atoms::directory::Create as DirCreate;
        use crate::atoms::file::{Chmod, Create, SetContents};
        use crate::utilities;

        let mut path = PathBuf::from(&self.to);

        if path.is_dir()
            && let Some(file_name) = PathBuf::from(self.from.clone()).file_name()
        {
            path = path.join(file_name);
        }

        if self.config.privileged {
            use crate::atoms::command::Exec;

            let privilege_provider =
                utilities::get_privilege_provider(context).unwrap_or_else(|| "sudo".to_string());

            let temp_name = format!(
                "etch-{}",
                path.display()
                    .to_string()
                    .replace('/', "-")
                    .trim_matches('-')
            );
            let temp_path = std::env::temp_dir().join(&temp_name);

            let dest_parent = path
                .parent()
                .ok_or_else(|| anyhow!("Failed to get parent directory for FileCopy action"))?
                .to_path_buf();

            let mut steps: Vec<crate::steps::Step> = vec![];

            // Stash original before privileged overwrite (best-effort)
            steps.push(crate::steps::Step {
                atom: Box::new(crate::atoms::file::Stash {
                    path: path.clone(),
                    manifest: manifest.name.clone().unwrap_or_default(),
                    keep: 3,
                }),
                initializers: vec![],
                finalizers: vec![],
            });

            // Write content to tempfile (non-privileged)
            if let Some(passphrase) = self.passphrase.clone() {
                steps.push(crate::steps::Step {
                    atom: Box::new(crate::atoms::file::Decrypt {
                        encrypted_content: contents,
                        path: temp_path.clone(),
                        passphrase,
                    }),
                    initializers: vec![],
                    finalizers: vec![],
                });
            } else {
                steps.push(crate::steps::Step {
                    atom: Box::new(SetContents {
                        path: temp_path.clone(),
                        contents,
                    }),
                    initializers: vec![],
                    finalizers: vec![],
                });
            }

            // sudo mkdir -p dest_parent
            steps.push(crate::steps::Step {
                atom: Box::new(Exec {
                    command: "mkdir".into(),
                    arguments: vec!["-p".to_string(), dest_parent.display().to_string()],
                    privileged: true,
                    privilege_provider: privilege_provider.clone(),
                    ..Default::default()
                }),
                initializers: vec![],
                finalizers: vec![],
            });

            // sudo cp tempfile dest
            steps.push(crate::steps::Step {
                atom: Box::new(Exec {
                    command: "cp".into(),
                    arguments: vec![temp_path.display().to_string(), path.display().to_string()],
                    privileged: true,
                    privilege_provider: privilege_provider.clone(),
                    ..Default::default()
                }),
                initializers: vec![],
                finalizers: vec![],
            });

            // sudo chmod mode dest
            steps.push(crate::steps::Step {
                atom: Box::new(Exec {
                    command: "chmod".into(),
                    arguments: vec![format!("{:o}", self.chmod), path.display().to_string()],
                    privileged: true,
                    privilege_provider: privilege_provider.clone(),
                    ..Default::default()
                }),
                initializers: vec![],
                finalizers: vec![],
            });

            // sudo chown (unix only, both user AND group required)
            #[cfg(unix)]
            if let (Some(user), Some(group)) = (&self.owner_user, &self.owner_group) {
                steps.push(crate::steps::Step {
                    atom: Box::new(Exec {
                        command: "chown".into(),
                        arguments: vec![format!("{}:{}", user, group), path.display().to_string()],
                        privileged: true,
                        privilege_provider: privilege_provider.clone(),
                        ..Default::default()
                    }),
                    initializers: vec![],
                    finalizers: vec![],
                });
            }

            // rm tempfile (cleanup, non-privileged)
            steps.push(crate::steps::Step {
                atom: Box::new(Exec {
                    command: "rm".into(),
                    arguments: vec!["-f".to_string(), temp_path.display().to_string()],
                    privileged: false,
                    privilege_provider,
                    ..Default::default()
                }),
                initializers: vec![],
                finalizers: vec![],
            });

            return Ok(steps);
        }

        let parent = path.clone();
        let mut steps = vec![
            Step {
                atom: Box::new(crate::atoms::file::Stash {
                    path: path.clone(),
                    manifest: manifest.name.clone().unwrap_or_default(),
                    keep: 3,
                }),
                initializers: vec![],
                finalizers: vec![],
            },
            Step {
                atom: Box::new(DirCreate {
                    path: parent
                        .parent()
                        .ok_or_else(|| {
                            anyhow!("Failed to get parent directory for FileCopy action")
                        })?
                        .into(),
                }),
                initializers: vec![],
                finalizers: vec![],
            },
            Step {
                atom: Box::new(Create { path: path.clone() }),
                initializers: vec![],
                finalizers: vec![],
            },
            Step {
                atom: Box::new(Chmod {
                    path: path.clone(),
                    mode: self.chmod,
                }),
                initializers: vec![],
                finalizers: vec![],
            },
        ];

        #[cfg(unix)]
        let path_for_chown = path.clone();
        if let Some(passphrase) = self.passphrase.to_owned() {
            steps.push(Step {
                atom: Box::new(Decrypt {
                    encrypted_content: contents,
                    path,
                    passphrase,
                }),
                initializers: vec![],
                finalizers: vec![],
            });
        } else {
            steps.push(Step {
                atom: Box::new(SetContents { path, contents }),
                initializers: vec![],
                finalizers: vec![],
            });
        }

        #[cfg(unix)]
        if let Some(user) = self.owner_user.clone()
            && let Some(group) = self.owner_group.clone()
        {
            steps.push(Step {
                atom: Box::new(Chown {
                    path: path_for_chown,
                    owner: user.clone(),
                    group: group.clone(),
                }),
                initializers: vec![],
                finalizers: vec![],
            })
        }

        Ok(steps)
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Actions;

    #[test]
    fn it_can_be_deserialized() {
        let yaml = r#"
- action: file.copy
  from: a
  to: b
  chmod: "0777"
"#;

        let mut actions: Vec<Actions> = serde_yaml_ng::from_str(yaml).unwrap();

        match actions.pop() {
            Some(Actions::FileCopy(action)) => {
                assert_eq!("a", action.action.from);
                assert_eq!("b", action.action.to);
                assert_eq!(0o777, action.action.chmod);
            }
            _ => {
                panic!("FileCopy didn't deserialize to the correct type");
            }
        };
    }

    #[test]
    fn it_can_be_deserialized_chown() {
        let yaml = r#"
- action: file.copy
  from: a
  to: b
  chmod: "0777"
  owned_by_user: test
  owned_by_group: test
"#;

        let mut actions: Vec<Actions> = serde_yaml_ng::from_str(yaml).unwrap();

        match actions.pop() {
            Some(Actions::FileCopy(action)) => {
                assert_eq!("a", action.action.from);
                assert_eq!("b", action.action.to);
                assert_eq!(0o777, action.action.chmod);
                assert_eq!("test", action.action.owner_user.as_deref().unwrap());
                assert_eq!("test", action.action.owner_group.as_deref().unwrap());
            }
            _ => {
                panic!("FileCopy didn't deserialize to the correct type");
            }
        };
    }

    #[test]
    fn plan_returns_steps_for_valid_source() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("source.txt");
        std::fs::write(&src, b"hello").unwrap();

        let action = FileCopy {
            from: src.display().to_string(),
            to: tmp.path().join("dest.txt").display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        // Stash + DirCreate + Create + Chmod + SetContents = 5 steps
        assert_eq!(5, steps.len());
    }

    #[test]
    fn plan_errors_when_source_missing() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let action = FileCopy {
            from: tmp.path().join("nonexistent.txt").display().to_string(),
            to: tmp.path().join("dest.txt").display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        assert!(action.plan(&manifest, &contexts).is_err());
    }

    #[test]
    fn plan_template_rendering() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        // Source file with a Tera template
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        let src = files_dir.join("tmpl.txt");
        std::fs::write(&src, b"hello world").unwrap();

        let action = FileCopy {
            from: "tmpl.txt".to_string(),
            to: tmp.path().join("output.txt").display().to_string(),
            template: true,
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        assert_eq!(5, steps.len()); // Stash + DirCreate + Create + Chmod + SetContents
    }

    #[test]
    fn plan_with_passphrase_uses_decrypt_step() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        let src = files_dir.join("secret.txt");
        std::fs::write(&src, b"encrypted content").unwrap();

        let action = FileCopy {
            from: "secret.txt".to_string(),
            to: tmp.path().join("output.txt").display().to_string(),
            passphrase: Some("password".to_string()),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        // Stash + DirCreate + Create + Chmod + Decrypt = 5 steps
        assert_eq!(5, steps.len());
    }

    #[test]
    fn plan_with_to_as_directory() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        let src = files_dir.join("myfile.txt");
        std::fs::write(&src, b"content").unwrap();

        // dest_dir is an existing directory
        let dest_dir = tmp.path().join("destdir");
        std::fs::create_dir_all(&dest_dir).unwrap();

        let action = FileCopy {
            from: "myfile.txt".to_string(),
            to: dest_dir.display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        assert_eq!(5, steps.len());
    }

    #[test]
    fn summarize_includes_paths() {
        use super::FileCopy;
        use crate::actions::Action;
        let action = FileCopy {
            from: "src.txt".to_string(),
            to: "dst.txt".to_string(),
            ..Default::default()
        };
        let summary = action.summarize();
        assert!(summary.contains("src.txt"));
        assert!(summary.contains("dst.txt"));
    }

    #[test]
    fn plan_template_rendering_error_returns_err() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        let src = files_dir.join("bad_tmpl.txt");
        // read_file_contents with a nonexistent path causes a Tera render error
        std::fs::write(
            &src,
            b"{{ read_file_contents(path=\"/no/such/path/xyz\") }}",
        )
        .unwrap();

        let action = FileCopy {
            from: "bad_tmpl.txt".to_string(),
            to: tmp.path().join("output.txt").display().to_string(),
            template: true,
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let result = action.plan(&manifest, &contexts);
        match result {
            Err(e) => assert!(
                e.to_string()
                    .contains("Failed to render contents for FileCopy action")
            ),
            Ok(_) => panic!("expected plan to fail on invalid template"),
        }
    }

    #[test]
    fn plan_template_error_holds_no_rendered_value() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(
            files_dir.join("bad_tmpl.txt"),
            b"password=hunter2 {{ \"hunter2\" | int }}",
        )
        .unwrap();

        let action = FileCopy {
            from: "bad_tmpl.txt".to_string(),
            to: tmp.path().join("output.txt").display().to_string(),
            template: true,
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let Err(error) = action.plan(&manifest, &contexts) else {
            panic!("expected plan to fail on invalid template");
        };
        let shown = format!("{error:?}");
        assert!(shown.contains("details withheld"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
    }

    #[test]
    fn it_can_be_deserialized_with_privileged() {
        use crate::actions::Actions;
        let yaml = r#"
- action: file.copy
  from: a
  to: /etc/b
  privileged: true
"#;
        let mut actions: Vec<Actions> = serde_yaml_ng::from_str(yaml).unwrap();
        match actions.pop() {
            Some(Actions::FileCopy(action)) => {
                assert!(action.action.config.privileged);
            }
            _ => panic!("FileCopy didn't deserialize"),
        }
    }

    #[test]
    fn plan_returns_exec_steps_when_privileged_no_template() {
        use super::FileCopy;
        use crate::actions::Action;
        use crate::actions::file::FileActionConfig;

        let tmp = tempfile::tempdir().unwrap();
        let real_tmp = tmp.path().canonicalize().unwrap();
        let files_dir = real_tmp.join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(files_dir.join("source.txt"), b"content").unwrap();

        let manifest = crate::manifests::Manifest {
            root_dir: Some(real_tmp.clone()),
            ..Default::default()
        };

        let action = FileCopy {
            from: "source.txt".to_string(),
            to: real_tmp.join("dest.txt").display().to_string(),
            config: FileActionConfig { privileged: true },
            ..Default::default()
        };
        let steps = action
            .plan(&manifest, &crate::contexts::Contexts::default())
            .unwrap();
        // Stash + SetContents(tempfile) + mkdir + cp + chmod + rm = 6 steps
        assert_eq!(6, steps.len());
        // Second step writes to a tempfile (index 1 after Stash at index 0)
        assert!(steps[1].atom.to_string().contains("etch-"));
    }

    #[test]
    fn plan_returns_setcontents_then_exec_when_privileged_template() {
        use super::FileCopy;
        use crate::actions::Action;
        use crate::actions::file::FileActionConfig;

        let tmp = tempfile::tempdir().unwrap();
        let real_tmp = tmp.path().canonicalize().unwrap();
        let files_dir = real_tmp.join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(files_dir.join("tmpl.txt"), b"hello world").unwrap();

        let manifest = crate::manifests::Manifest {
            root_dir: Some(real_tmp.clone()),
            ..Default::default()
        };

        let action = FileCopy {
            from: "tmpl.txt".to_string(),
            to: real_tmp.join("out.txt").display().to_string(),
            template: true,
            config: FileActionConfig { privileged: true },
            ..Default::default()
        };
        let steps = action
            .plan(&manifest, &crate::contexts::Contexts::default())
            .unwrap();
        // Stash + SetContents(tempfile) + mkdir + cp + chmod + rm = 6 steps
        assert_eq!(6, steps.len());
        // Second step writes to a tempfile path containing "etch-" (index 1 after Stash)
        assert!(steps[1].atom.to_string().contains("etch-"));
    }

    #[test]
    fn plan_privileged_with_passphrase_uses_decrypt_step() {
        use super::FileCopy;
        use crate::actions::Action;
        use crate::actions::file::FileActionConfig;

        let tmp = tempfile::tempdir().unwrap();
        let real_tmp = tmp.path().canonicalize().unwrap();
        let files_dir = real_tmp.join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(files_dir.join("secret.enc"), b"encrypted content").unwrap();

        let manifest = crate::manifests::Manifest {
            root_dir: Some(real_tmp.clone()),
            ..Default::default()
        };

        let action = FileCopy {
            from: "secret.enc".to_string(),
            to: real_tmp.join("out.txt").display().to_string(),
            passphrase: Some("hunter2".to_string()),
            config: FileActionConfig { privileged: true },
            ..Default::default()
        };
        let steps = action
            .plan(&manifest, &crate::contexts::Contexts::default())
            .unwrap();
        // Stash + Decrypt(tempfile) + mkdir + cp + chmod + rm = 6 steps
        assert_eq!(6, steps.len());
        // Second step is a Decrypt atom (tempfile has "etch-" in path, index 1 after Stash)
        assert!(steps[1].atom.to_string().contains("etch-"));
    }

    #[cfg(unix)]
    #[test]
    fn plan_privileged_with_owner_adds_chown_step() {
        use super::FileCopy;
        use crate::actions::Action;
        use crate::actions::file::FileActionConfig;

        let tmp = tempfile::tempdir().unwrap();
        let real_tmp = tmp.path().canonicalize().unwrap();
        let files_dir = real_tmp.join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(files_dir.join("source.txt"), b"content").unwrap();

        let manifest = crate::manifests::Manifest {
            root_dir: Some(real_tmp.clone()),
            ..Default::default()
        };

        let action = FileCopy {
            from: "source.txt".to_string(),
            to: real_tmp.join("dest.txt").display().to_string(),
            owner_user: Some("root".to_string()),
            owner_group: Some("root".to_string()),
            config: FileActionConfig { privileged: true },
            ..Default::default()
        };
        let steps = action
            .plan(&manifest, &crate::contexts::Contexts::default())
            .unwrap();
        // Stash + SetContents(tempfile) + mkdir + cp + chmod + chown + rm = 7 steps
        assert_eq!(7, steps.len());
        // chown step contains "chown" (index 5 after Stash prepended at index 0)
        assert!(steps[5].atom.to_string().contains("chown"));
    }

    #[test]
    fn plan_prepends_stash_step_when_dest_exists() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("files");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("source.txt"), b"new content").unwrap();

        let dest = tmp.path().join("dest.txt");
        std::fs::write(&dest, b"original content").unwrap();

        let action = FileCopy {
            from: "source.txt".to_string(),
            to: dest.display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        assert_eq!(
            5,
            steps.len(),
            "stash step must be prepended when dest exists"
        );
        assert!(
            steps[0].atom.to_string().contains("Stash"),
            "first step must be Stash"
        );
    }

    #[test]
    fn plan_has_stash_step_even_when_dest_absent() {
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("files");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("source.txt"), b"content").unwrap();

        let action = FileCopy {
            from: "source.txt".to_string(),
            to: tmp.path().join("new_dest.txt").display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let steps = action.plan(&manifest, &contexts).unwrap();
        assert_eq!(
            5,
            steps.len(),
            "stash step always present in non-privileged path"
        );
        assert!(steps[0].atom.to_string().contains("Stash"));
    }

    #[test]
    fn plan_errors_when_source_is_directory() {
        // fs::read() on a directory returns an OS error (not NotFound), covering
        // the _ => branch in FileAction::load()
        use super::FileCopy;
        use crate::actions::Action;
        let tmp = tempfile::tempdir().unwrap();
        let files_dir = tmp.path().join("files");
        std::fs::create_dir_all(&files_dir).unwrap();
        // Create a directory where a file is expected
        std::fs::create_dir(files_dir.join("mydir.txt")).unwrap();

        let action = FileCopy {
            from: "mydir.txt".to_string(),
            to: tmp.path().join("output.txt").display().to_string(),
            ..Default::default()
        };
        let manifest = crate::test_helpers::make_manifest(tmp.path());
        let contexts = crate::test_helpers::make_contexts();
        let result = action.plan(&manifest, &contexts);
        assert!(result.is_err());
    }
}
