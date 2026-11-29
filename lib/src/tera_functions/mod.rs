use tera::{Context, Error, ErrorKind, Function, Kwargs, State, Tera, TeraResult, Value};

const WITHHELD: &str = "template error (details withheld: they may hold a value)";

/// Error messages that name template identifiers and types but never hold a rendered
/// value. Anything else is withheld: Tera 2 quotes values such as a failed `int` input
/// in its messages, and a value may be a secret from `get_env` or a file. `throw` can imitate these
/// prefixes, so a template author can still choose to show a value.
const VALUE_FREE_MESSAGES: &[&str] = &[
    "Variable `",
    "Field `",
    "Missing keyword argument `",
    "get_env: ",
    "read_file_contents: ",
];

/// Renders a template without HTML escaping. The error holds the cause and its position
/// but neither template source nor rendered values.
pub fn render(tera: &Tera, template: &str, context: &Context) -> anyhow::Result<String> {
    tera.render_str(template, context, false)
        .map_err(|error| anyhow::anyhow!(describe(&error)))
}

fn describe(error: &Error) -> String {
    let (report, message) = match error.kind() {
        ErrorKind::SyntaxError(report) => (report, report.message()),
        ErrorKind::RenderingError(report) => (report, value_free(report.message())),
        ErrorKind::Msg(reports) => return unknown_name(reports).unwrap_or(WITHHELD).to_string(),
        _ => return WITHHELD.to_string(),
    };
    let span = report.span();
    format!(
        "{message} at line {}, column {}",
        span.start_line,
        span.start_col + 1
    )
}

/// Tera joins the full reports for unknown names into one message. Only the headline is
/// safe to show: the rest is template source.
fn unknown_name(reports: &str) -> Option<&str> {
    reports
        .lines()
        .filter_map(|line| line.strip_prefix("error: "))
        .find(|line| line.starts_with("Unknown ") && line.ends_with('`'))
}

fn value_free(message: &str) -> &str {
    if VALUE_FREE_MESSAGES.iter().any(|p| message.starts_with(p)) {
        // Tera lists every name in scope after this, the whole environment for `env`.
        message.split(" Available ").next().unwrap_or(message)
    } else {
        WITHHELD
    }
}

fn string_argument(function: &str, argument: &str, kwargs: &Kwargs) -> TeraResult<String> {
    let value: Value = kwargs.must_get(argument)?;
    value
        .as_str()
        .map(String::from)
        .ok_or_else(|| Error::message(format!("{function}: argument '{argument}' is not a string")))
}

#[derive(Debug)]
pub struct ReadFileContents;

impl Function<TeraResult<Value>> for ReadFileContents {
    fn call(&self, kwargs: Kwargs, _: &State) -> TeraResult<Value> {
        let path = string_argument("read_file_contents", "path", &kwargs)?;
        // The path is not shown: it may be a rendered value.
        let content = std::fs::read_to_string(&path).map_err(|err| {
            Error::message(format!("read_file_contents: cannot read the file: {err}"))
        })?;
        Ok(content.trim().into())
    }
}

/// Reads an environment variable. Tera 1 shipped this as a builtin; Tera 2 does not.
#[derive(Debug)]
pub struct GetEnv;

impl Function<TeraResult<Value>> for GetEnv {
    fn call(&self, kwargs: Kwargs, _: &State) -> TeraResult<Value> {
        let name = string_argument("get_env", "name", &kwargs)?;
        if let Ok(value) = std::env::var(&name) {
            return Ok(value.into());
        }
        kwargs.get::<Value>("default")?.ok_or_else(|| {
            // The name is not shown: it may be a rendered value.
            Error::message("get_env: environment variable not found or not UTF-8")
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

    fn render(template: &str) -> anyhow::Result<String> {
        let mut tera = Tera::default();
        register_functions(&mut tera);
        let mut context = Context::new();
        let variables = std::collections::HashMap::from([("foo", "a&<b>"), ("secret", "hunter2")]);
        context.insert("variables", &variables);
        super::render(&tera, template, &context)
    }

    fn render_error(template: &str) -> String {
        format!("{:?}", render(template).unwrap_err())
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
    fn get_env_unset_without_a_default_is_an_error() {
        let _guard = EnvGuard::remove("ETCH_GET_ENV_TEST");
        let error = render("{{ get_env(name=\"ETCH_GET_ENV_TEST\") }}").unwrap_err();
        let expected = "get_env: environment variable not found";
        assert!(error.to_string().contains(expected), "{error}");
    }

    #[test]
    fn functions_reject_a_missing_or_non_string_argument() {
        for (function, argument) in [("get_env", "name"), ("read_file_contents", "path")] {
            let missing = render_error(&format!("{{{{ {function}() }}}}"));
            assert!(
                missing.contains(&format!("Missing keyword argument `{argument}`")),
                "{missing}"
            );
            let number = render_error(&format!("{{{{ {function}({argument}=1) }}}}"));
            let expected = format!("{function}: argument '{argument}' is not a string");
            assert!(number.contains(&expected), "{number}");
        }
    }

    #[test]
    fn errors_hold_no_rendered_value_or_template_source() {
        for template in [
            "literal-text {{ variables.secret | int }}",
            "literal-text {{ variables.secret | float }}",
            "literal-text {{ variables.secret | pluralize }}",
            "literal-text {{ throw(message=variables.secret) }}",
            "literal-text {{ [variables.secret, 1] | sort }}",
            "literal-text {{ variables.secret | round(method=variables.secret) }}",
            "literal-text {{ nope }}",
            "literal-text {{ variables.nope }}",
            "literal-text {{ variables.secret[variables.secret] }}",
            "literal-text {{ variables[variables.secret] }}",
            "literal-text {{ 1 is containing(pat=variables.secret) }}",
            "literal-text {{ get_env(name=variables.secret) }}",
            "literal-text {{ read_file_contents(path=variables.secret) }}",
            "literal-text {{ if }}",
        ] {
            let error = render(template).expect_err(template);
            let shown = format!("{error:?} {error:#}");
            assert!(!shown.contains("hunter2"), "{template}: {shown}");
            assert!(!shown.contains("literal-text"), "{template}: {shown}");
        }
    }

    #[test]
    fn a_withheld_error_still_gives_its_position() {
        let error = render_error("line one\n{{ variables.secret | int }}");
        assert!(error.contains("details withheld"), "{error}");
        assert!(error.contains("at line 2, column 23"), "{error}");
    }

    #[test]
    fn an_undefined_name_is_reported_without_the_names_in_scope() {
        let error = render_error("{{ variables.nope }}");
        assert!(error.contains("Field `nope` is not defined"), "{error}");
        assert!(!error.contains("secret"), "{error}");
        assert!(render_error("{{ my_var }}").contains("Variable `my_var` is not defined"));
    }

    #[test]
    fn an_unknown_function_or_filter_is_named() {
        for (template, expected) in [
            ("literal-text {{ nope() }}", "Unknown function `nope`"),
            ("literal-text {{ 1 | nope }}", "Unknown filter `nope`"),
            ("literal-text {{ 1 is nope }}", "Unknown test `nope`"),
        ] {
            let error = render_error(template);
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("literal-text"), "{error}");
        }
    }

    #[test]
    fn only_an_unknown_name_headline_is_taken_from_a_joined_report() {
        let report = "error: ends with a tick `hunter2`\n1 | Unknown hunter2`\n\
                      error: Unknown hunter2 then more\nerror: Unknown test `x`\n";
        assert_eq!(unknown_name(report), Some("Unknown test `x`"));
        assert_eq!(unknown_name("error: ends with a tick `hunter2`"), None);
        assert_eq!(unknown_name("error: Unknown hunter2 then more"), None);
        assert_eq!(unknown_name(""), None);
    }

    #[test]
    fn a_syntax_error_is_reported_with_its_position() {
        let error = render_error("a\n{{ 1 + }}");
        assert!(error.contains("line 2"), "{error}");
        assert!(!error.contains("withheld"), "{error}");
    }

    #[test]
    fn read_file_contents_error_gives_the_cause() {
        let error = render("{{ read_file_contents(path=\"/no/such/file\") }}").unwrap_err();
        let expected = "read_file_contents: cannot read the file: No such file";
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
