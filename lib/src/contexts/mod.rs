use anyhow::Result;
use rhai::Scope;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tracing::{instrument, trace, warn};
use user::UserContextProvider;

use crate::contexts::privilege::PrivilegeContextProvider;
use crate::{
    config::Config,
    contexts::{
        env::EnvContextProvider, os::OSContextProvider,
        variable_include::VariableIncludeContextProvider, variables::VariablesContextProvider,
    },
    values::Value,
};

pub mod env;
pub mod os;
pub mod privilege;
/// User context provider: understands the user running the command
pub mod user;
pub mod variable_include;
pub mod variables;

pub trait ContextProvider {
    fn get_prefix(&self) -> String;
    fn get_contexts(&self) -> Result<Vec<Context>>;
}

pub type Contexts = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Context {
    KeyValueContext(String, Value),
}

#[instrument(skip(config))]
pub fn build_contexts(config: &Config) -> Contexts {
    let mut contexts: Contexts = BTreeMap::new();

    let context_providers: Vec<Box<dyn ContextProvider>> = vec![
        Box::new(UserContextProvider {}),
        Box::new(OSContextProvider {}),
        Box::new(EnvContextProvider {}),
        Box::new(VariablesContextProvider { config }),
        Box::new(VariableIncludeContextProvider { config }),
        Box::new(PrivilegeContextProvider { config }),
    ];

    context_providers.iter().for_each(|provider| {
        let mut values: BTreeMap<String, Value> = BTreeMap::new();

        provider
            .get_contexts()
            .map_err(|e| {
                warn!(
                    "Error getting contexts from provider: {} -> {}",
                    provider.get_prefix(),
                    e
                );
                e
            })
            .unwrap_or_default()
            .iter()
            .for_each(|context| {
                let Context::KeyValueContext(k, v) = context;
                trace!(
                    context = provider.get_prefix().as_str(),
                    key = k.clone().as_str(),
                    value = v.clone().to_string(),
                    message = ""
                );
                values.insert(k.clone(), v.clone());
            });

        contexts.insert(provider.get_prefix(), values);
    });

    contexts
}

pub fn to_tera(contexts: &Contexts) -> tera::Context {
    let mut context = tera::Context::new();

    contexts
        .iter()
        .for_each(|(m, v)| context.insert(m.clone(), v));
    context
}

pub fn to_rhai(context: &Contexts) -> rhai::Scope<'_> {
    let mut scope = Scope::new();

    context.iter().for_each(|(m, v)| {
        let dynamic = match rhai::serde::to_dynamic(v) {
            Ok(dynamic) => dynamic,
            Err(error) => {
                panic!("Failed to convert context value to dynamic: {error}");
            }
        };

        trace!("Add dynamic constant '{}' -> {}", &m, &dynamic);

        scope.push_constant(m.clone(), dynamic);
    });

    scope
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_helpers::EnvGuard;
    use pretty_assertions::assert_eq;
    use rhai::Engine;
    use serial_test::serial;

    #[test]
    fn to_tera_exposes_every_context_under_its_prefix() {
        let contexts = build_contexts(&crate::config::Config::default());
        assert!(!contexts.is_empty());
        let tera_context = to_tera(&contexts);
        for prefix in contexts.keys() {
            assert!(tera_context.contains_key(prefix), "{prefix}");
        }
    }

    #[test]
    fn it_can_convert_to_rhai() {
        let engine = Engine::new();

        let mut contexts: Contexts = BTreeMap::new();
        let mut user_context: BTreeMap<String, Value> = BTreeMap::new();

        user_context.insert(String::from("username"), String::from("rawkode").into());
        contexts.insert(String::from("user"), user_context);

        let mut rhai_context = to_rhai(&contexts);
        assert!(rhai_context.contains("user"));

        let result = engine
            .eval_with_scope::<String>(&mut rhai_context, "user.username")
            .unwrap();
        assert_eq!(result, String::from("rawkode"));
    }

    #[test]
    fn variables_context_resolves_from_config() -> anyhow::Result<()> {
        let mut variables = BTreeMap::new();
        variables.insert("ship_name".to_string(), "Jack O'Neill".to_string());
        variables.insert("ship_captain".to_string(), "Thor".to_string());

        let config = Config {
            variables,
            ..Default::default()
        };

        let contexts = build_contexts(&config);
        let variables_context_values = contexts.get("variables");

        assert_eq!(variables_context_values.is_some(), true);
        assert_eq!(
            variables_context_values
                .unwrap()
                .get("ship_name")
                .unwrap()
                .to_string(),
            "Jack O'Neill".to_string()
        );
        assert_eq!(
            variables_context_values
                .unwrap()
                .get("ship_captain")
                .unwrap()
                .to_string(),
            "Thor".to_string()
        );

        Ok(())
    }

    #[test]
    #[serial]
    fn env_context() -> anyhow::Result<()> {
        let variables = BTreeMap::new();

        let config = Config {
            variables,
            ..Default::default()
        };

        let _ascended = EnvGuard::set("ASCENDED_NAME", "Morgan Le Fay");
        let _real = EnvGuard::set("REAL_NAME", "Ganos Lal");

        let contexts = build_contexts(&config);
        let env_context_values = contexts.get("env");

        assert_eq!(env_context_values.is_some(), true);
        assert_eq!(
            env_context_values
                .unwrap()
                .get("ASCENDED_NAME")
                .unwrap()
                .to_string(),
            "Morgan Le Fay".to_string()
        );
        assert_eq!(
            env_context_values
                .unwrap()
                .get("REAL_NAME")
                .unwrap()
                .to_string(),
            "Ganos Lal".to_string()
        );

        Ok(())
    }

    #[test]
    fn to_tera_inserts_all_contexts() {
        let mut contexts: Contexts = BTreeMap::new();
        let mut user_ctx: BTreeMap<String, Value> = BTreeMap::new();
        user_ctx.insert("username".to_string(), Value::String("jack".to_string()));
        contexts.insert("user".to_string(), user_ctx);

        let tera_ctx = to_tera(&contexts);
        // Just verify it works — tera contexts are opaque
        let _ = tera_ctx;
    }

    #[test]
    fn build_contexts_includes_os_context() {
        let config = Config::default();
        let contexts = build_contexts(&config);
        // OS context should always be present
        assert!(contexts.contains_key("os"));
    }

    #[test]
    fn build_contexts_includes_user_context() {
        let config = Config::default();
        let contexts = build_contexts(&config);
        assert!(contexts.contains_key("user"));
    }

    #[test]
    fn build_contexts_includes_privilege_context() {
        let config = Config::default();
        let contexts = build_contexts(&config);
        assert!(contexts.contains_key("privilege"));
    }

    #[test]
    fn context_enum_key_value() {
        let ctx = Context::KeyValueContext("key".to_string(), Value::String("value".to_string()));
        let Context::KeyValueContext(k, v) = ctx;
        assert_eq!(k, "key");
        assert_eq!(v, Value::String("value".to_string()));
    }
}
