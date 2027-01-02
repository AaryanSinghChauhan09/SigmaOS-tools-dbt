#![forbid(unsafe_code)]

//! SigmaOS-tools-dbt — dbt model DAG compiler CLI.
//!
//! Commands:
//!   compile <dir|file.sql> [more...]   parse models ({{ ref('x') }}
//!                                      deps), print topological order
//!   deps <dir|file.sql>                print each model's dependencies

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use SigmaOS_tools_dbt::{DbtCompiler, DbtModel};

fn collect_sql(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
                .map_err(|e| format!("{p}: {e}"))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().map(|x| x == "sql").unwrap_or(false))
                .collect();
            entries.sort();
            out.extend(entries);
        } else if path.is_file() {
            out.push(path.to_path_buf());
        } else {
            return Err(format!("not found: {p}"));
        }
    }
    Ok(out)
}

fn load_models(files: &[PathBuf]) -> Result<Vec<DbtModel>, String> {
    let mut models = Vec::new();
    for f in files {
        let sql = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let name = f
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| f.display().to_string());
        models.push(DbtCompiler::parse_model(&name, &sql));
    }
    Ok(models)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || (args[0] != "compile" && args[0] != "deps") {
        eprintln!("usage: dbt compile|deps <dir|file.sql> [...]");
        return ExitCode::from(2);
    }
    let files = match collect_sql(&args[1..]) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    if files.is_empty() {
        eprintln!("no .sql model files found");
        return ExitCode::FAILURE;
    }
    let models = match load_models(&files) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match args[0].as_str() {
        "deps" => {
            for m in &models {
                println!("{}: {:?}", m.name, m.dependencies);
            }
            ExitCode::SUCCESS
        }
        _ => match DbtCompiler::compile_dag(&models) {
            Ok(order) => {
                for (i, name) in order.iter().enumerate() {
                    println!("{}. {}", i + 1, name);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
    }
}
