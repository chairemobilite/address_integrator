use backend::cli::update_rqa::{update_rqa, UpdateRqaOptions, PUBLISHED_FILE_URL};
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "update-rqa",
    author = "Chaire Mobilité",
    version,
    about = "Add versions of the Référentiel québécois des adresses (RQA) to the history of its addresses, and replace the addresses by the latest one"
)]
struct Cli {
    /// Files of the versions to add, from the oldest one to the latest one: .gpkg, .csv, or .zip containing one.
    /// Without files, the published file is downloaded when it is a new one
    #[arg(short, long, value_name = "FILE", num_args = 1..)]
    file: Vec<PathBuf>,

    /// URL of the published GPKG
    #[arg(long, default_value = PUBLISHED_FILE_URL)]
    url: String,

    /// Directory of the downloaded files, kept to import them again
    #[arg(long, default_value = concat!(env!("CARGO_MANIFEST_DIR"), "/../../backups/rqa"))]
    directory: PathBuf,

    /// Add a version with far fewer addresses than the previous one, or without any address of a municipality
    #[arg(long)]
    force: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    update_rqa(UpdateRqaOptions {
        files: args.file,
        url: args.url,
        directory: args.directory,
        force: args.force,
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parse() {
        let cli = Cli::parse_from(["update-rqa", "--file", "a.zip", "b.gpkg", "--force"]);
        assert_eq!(cli.file, ["a.zip", "b.gpkg"].map(PathBuf::from));
        assert!(cli.force);
        let cli = Cli::parse_from(["update-rqa"]);
        assert!(cli.file.is_empty());
        assert_eq!(cli.url, PUBLISHED_FILE_URL);
        assert!(cli.directory.ends_with("backups/rqa"));
    }
}
