//! The CLI face of provider operations: complete bodies from a file or stdin.

use prowlarr_core::{ForceSave, ForceTest};
use serde_json::Value;

use super::{
    Action, BulkDelete, BulkFamily, BulkUpdate, Create, Delete, Family, Get, List, Schema, Test,
    TestAll, Update,
};
use crate::Failure;
use crate::cli::{CliOperation, NoArgs, Outcome, SourceArgs, id_list, read_json};

/// Arguments naming one persisted resource.
#[derive(Debug, clap::Args)]
pub struct IdArgs<K: Family> {
    /// Persisted resource ID.
    #[arg(help = format!("Positive persisted {} identifier", K::ADJECTIVE))]
    pub id: K::Id,
}

/// `create` arguments.
#[derive(Debug, clap::Args)]
pub struct CreateArgs {
    /// JSON source path, or `-` for stdin.
    pub source: String,
    /// Save despite validation warnings; an invalid setting or, when enabled, a
    /// failed connection test still refuses the save.
    #[arg(long)]
    pub force_save: bool,
}

/// `update` arguments.
#[derive(Debug, clap::Args)]
pub struct UpdateArgs<K: Family> {
    /// Persisted resource ID. The document has the same ID or none.
    #[arg(help = format!("Positive persisted {} identifier; the document has the same id or none", K::ADJECTIVE))]
    pub id: K::Id,
    /// JSON source path, or `-` for stdin.
    pub source: String,
    /// Save despite validation warnings and without a connection test; an
    /// invalid setting still refuses the save.
    #[arg(long)]
    pub force_save: bool,
}

/// `test` arguments.
#[derive(Debug, clap::Args)]
pub struct TestArgs {
    /// JSON source path, or `-` for stdin.
    pub source: String,
    /// Run the external test despite built-in validation warnings.
    #[arg(long)]
    pub force_test: bool,
}

/// `action` arguments.
#[derive(Debug, clap::Args)]
pub struct ActionArgs {
    /// Exact upstream action name.
    pub name: String,
    /// JSON source path, or `-` for stdin.
    pub source: String,
}

const fn force_save(force: bool) -> ForceSave {
    if force { ForceSave::Yes } else { ForceSave::No }
}

const fn force_test(force: bool) -> ForceTest {
    if force { ForceTest::Yes } else { ForceTest::No }
}

fn is_valid(result: &Value) -> bool {
    result.get("isValid").and_then(Value::as_bool) == Some(true)
}

fn validation_outcome<K: Family>(valid: bool) -> Outcome {
    if valid {
        Outcome::Success
    } else {
        Outcome::Failed(format!("{} validation failed", K::ADJECTIVE))
    }
}

impl<K: Family> CliOperation for List<K> {
    type Args = NoArgs;
    fn params(_args: &NoArgs, _stdin: &mut dyn std::io::Read) -> Result<(), Failure> {
        Ok(())
    }
}

impl<K: Family> CliOperation for Get<K> {
    type Args = IdArgs<K>;
    fn params(args: &IdArgs<K>, _stdin: &mut dyn std::io::Read) -> Result<K::Id, Failure> {
        Ok(args.id)
    }
}

impl<K: Family> CliOperation for Create<K> {
    type Args = CreateArgs;
    fn params(args: &CreateArgs, stdin: &mut dyn std::io::Read) -> Result<(K, ForceSave), Failure> {
        Ok((read_json(&args.source, stdin)?, force_save(args.force_save)))
    }
}

impl<K: Family> CliOperation for Update<K> {
    type Args = UpdateArgs<K>;
    fn params(
        args: &UpdateArgs<K>,
        stdin: &mut dyn std::io::Read,
    ) -> Result<(K::Id, K, ForceSave), Failure> {
        Ok((
            args.id,
            read_json(&args.source, stdin)?,
            force_save(args.force_save),
        ))
    }
}

impl<K: Family> CliOperation for Delete<K> {
    type Args = IdArgs<K>;
    fn params(args: &IdArgs<K>, _stdin: &mut dyn std::io::Read) -> Result<K::Id, Failure> {
        Ok(args.id)
    }
    fn target(id: &K::Id) -> Option<String> {
        Some(id.to_string())
    }
}

impl<K: Family> CliOperation for Schema<K> {
    type Args = NoArgs;
    fn params(_args: &NoArgs, _stdin: &mut dyn std::io::Read) -> Result<(), Failure> {
        Ok(())
    }
}

impl<K: Family> CliOperation for Test<K> {
    type Args = TestArgs;
    fn params(args: &TestArgs, stdin: &mut dyn std::io::Read) -> Result<(K, ForceTest), Failure> {
        Ok((read_json(&args.source, stdin)?, force_test(args.force_test)))
    }
    fn outcome(_args: &TestArgs, output: &Value) -> Outcome {
        validation_outcome::<K>(is_valid(output))
    }
}

impl<K: Family> CliOperation for TestAll<K> {
    type Args = NoArgs;
    fn params(_args: &NoArgs, _stdin: &mut dyn std::io::Read) -> Result<(), Failure> {
        Ok(())
    }
    fn outcome(_args: &NoArgs, output: &Value) -> Outcome {
        let all_valid = output
            .as_array()
            .is_none_or(|results| results.iter().all(is_valid));
        validation_outcome::<K>(all_valid)
    }
}

impl<K: Family> CliOperation for Action<K> {
    type Args = ActionArgs;
    fn params(args: &ActionArgs, stdin: &mut dyn std::io::Read) -> Result<(String, K), Failure> {
        Ok((args.name.clone(), read_json(&args.source, stdin)?))
    }
}

impl<K: BulkFamily> CliOperation for BulkUpdate<K> {
    type Args = SourceArgs;
    fn params(args: &SourceArgs, stdin: &mut dyn std::io::Read) -> Result<K::Bulk, Failure> {
        read_json(&args.source, stdin)
    }
}

impl<K: BulkFamily> CliOperation for BulkDelete<K> {
    type Args = SourceArgs;
    fn params(args: &SourceArgs, stdin: &mut dyn std::io::Read) -> Result<K::Bulk, Failure> {
        read_json(&args.source, stdin)
    }
    fn target(bulk: &K::Bulk) -> Option<String> {
        Some(id_list(K::bulk_ids(bulk)))
    }
}
