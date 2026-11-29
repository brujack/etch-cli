use tera::{Error, Function, Kwargs, State, Tera, TeraResult, Value};

#[derive(Debug)]
pub struct ReadFileContents;

impl Function<TeraResult<Value>> for ReadFileContents {
    fn call(&self, kwargs: Kwargs, _: &State) -> TeraResult<Value> {
        let path: String = kwargs.must_get("path")?;
        let content = std::fs::read_to_string(&path).map_err(|err| {
            Error::message(format!("read_file_contents: cannot read '{path}': {err}"))
        })?;
        Ok(content.trim().into())
    }
}

/// Reads an environment variable. Tera 1 shipped this as a builtin; Tera 2 does not.
#[derive(Debug)]
pub struct GetEnv;

impl Function<TeraResult<Value>> for GetEnv {
    fn call(&self, kwargs: Kwargs, _: &State) -> TeraResult<Value> {
        let name: String = kwargs.must_get("name")?;
        if let Ok(value) = std::env::var(&name) {
            return Ok(value.into());
        }
        kwargs.get::<Value>("default")?.ok_or_else(|| {
            Error::message(format!(
                "get_env: environment variable '{name}' not found or not UTF-8"
            ))
        })
    }
}

pub fn register_functions(tera: &mut Tera) {
    tera.register_function("read_file_contents", ReadFileContents);
    tera.register_function("get_env", GetEnv);
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_helpers::EnvGuard;
    use serial_test::serial;
    use std::io::Write;
    use tera::{Context, Tera};

    #[test]
    fn missing_path_arg_returns_error() {
        let mut tera = Tera::default();
        tera.register_function("read_file_contents", ReadFileContents);

        let template = "{{ read_file_contents() }}";
        let result = tera.render_str(template, &Context::new(), false);
        assert!(result.is_err());
    }

    #[test]
    fn nonexistent_file_returns_error() {
        let mut tera = Tera::default();
        tera.register_function("read_file_contents", ReadFileContents);

        let template =
            "{{ read_file_contents(path=\"/nonexistent/path/that/does/not/exist.txt\") }}";
        let result = tera.render_str(template, &Context::new(), false);
        assert!(result.is_err());
    }

    #[test]
    fn register_functions_adds_to_tera() {
        let mut tera = Tera::default();
        register_functions(&mut tera);

        // Creating a template that uses the function will work if registered
        let template = "{{ read_file_contents(path=\"/nonexistent\") }}";
        let result = tera.render_str(template, &Context::new(), false);
        // Should fail because file doesn't exist, not because function is unregistered
        assert!(result.is_err());
    }

    #[test]
    fn can_read_from_file() -> anyhow::Result<()> {
        let mut tera = Tera::default();
        tera.register_function("read_file_contents", ReadFileContents);

        let mut file = tempfile::NamedTempFile::new()?;

        let file_content = r#"
FKBR
KUCI
SXOE

"#;

        write!(file.as_file_mut(), "{file_content}")?;

        let template = format!(
            "{{{{ read_file_contents(path=\"{}\") }}}}",
            file.path().display()
        );

        let content = tera.render_str(&template, &Context::new(), false)?;

        let expected_file_content = r#"FKBR
KUCI
SXOE"#;

        assert_eq!(expected_file_content, content);

        Ok(())
    }

    fn render(template: &str) -> TeraResult<String> {
        let mut tera = Tera::default();
        register_functions(&mut tera);
        let mut context = Context::new();
        context.insert(
            "variables",
            &std::collections::HashMap::from([("foo", "a&<b>")]),
        );
        tera.render_str(template, &context, false)
    }

    #[test]
    #[serial]
    fn get_env_returns_the_value_and_ignores_the_default() {
        let _guard = EnvGuard::set("ETCH_GET_ENV_TEST", "from env");
        assert_eq!(
            render("{{ get_env(name=\"ETCH_GET_ENV_TEST\") }}").unwrap(),
            "from env"
        );
        assert_eq!(
            render("{{ get_env(name=\"ETCH_GET_ENV_TEST\", default=\"d\") }}").unwrap(),
            "from env"
        );
    }

    #[test]
    #[serial]
    fn get_env_keeps_an_empty_value() {
        let _guard = EnvGuard::set("ETCH_GET_ENV_TEST", "");
        assert_eq!(
            render("[{{ get_env(name=\"ETCH_GET_ENV_TEST\", default=\"d\") }}]").unwrap(),
            "[]"
        );
    }

    #[test]
    #[serial]
    fn get_env_uses_the_default_when_unset() {
        let _guard = EnvGuard::remove("ETCH_GET_ENV_TEST");
        assert_eq!(
            render("{{ get_env(name=\"ETCH_GET_ENV_TEST\", default=\"d\") }}").unwrap(),
            "d"
        );
    }

    #[test]
    #[serial]
    fn get_env_unset_without_a_default_names_the_variable() {
        let _guard = EnvGuard::remove("ETCH_GET_ENV_TEST");
        let error = render("{{ get_env(name=\"ETCH_GET_ENV_TEST\") }}").unwrap_err();
        let expected = "environment variable 'ETCH_GET_ENV_TEST' not found";
        assert!(error.to_string().contains(expected), "{error}");
    }

    #[test]
    fn get_env_rejects_a_missing_or_non_string_name() {
        assert!(render("{{ get_env() }}").is_err());
        assert!(render("{{ get_env(name=1) }}").is_err());
    }

    #[test]
    fn read_file_contents_rejects_a_non_string_path() {
        assert!(render("{{ read_file_contents(path=1) }}").is_err());
    }

    #[test]
    fn read_file_contents_error_names_the_path() {
        let error = render("{{ read_file_contents(path=\"/no/such/file\") }}").unwrap_err();
        let expected = "cannot read '/no/such/file'";
        assert!(error.to_string().contains(expected), "{error}");
    }

    #[test]
    fn values_are_not_html_escaped() {
        assert_eq!(render("{{ variables.foo }}").unwrap(), "a&<b>");
    }

    #[test]
    fn default_applies_to_a_missing_key() {
        assert_eq!(
            render("{{ variables.nope | default(value=\"d\") }}").unwrap(),
            "d"
        );
    }

    #[test]
    fn an_undefined_variable_is_an_error() {
        assert!(render("{{ my_var }}").is_err());
        assert!(render("{{ variables.nope }}").is_err());
    }
}
