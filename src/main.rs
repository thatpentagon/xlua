//! Xlua command-line interface.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};

use xlua::compiler::{self, CompileOptions};
use xlua::roblox;

#[derive(Parser)]
#[command(
    name = "xlua",
    version,
    about = "Transpile Xlua (Python-like) source into Roblox Luau"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Xlua source files or directories to compile.
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,

    /// Output directory for generated Luau (mirrors input structure).
    #[arg(short, long, value_name = "DIR")]
    out: Option<PathBuf>,

    /// Inline imported modules instead of emitting `require`.
    #[arg(long)]
    inline: bool,

    /// Number of worker threads for parallel compilation.
    #[arg(long, short = 'j', alias = "jobs", value_name = "N")]
    threads: Option<usize>,

    /// Output format for the generated code.
    #[arg(long, value_enum, default_value_t = Emit::Luau)]
    emit: Emit,

    /// Only check for errors; write nothing.
    #[arg(long)]
    check: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize a Rojo project file for this source tree.
    InitProject {
        /// Project name.
        #[arg(default_value = "xlua-project")]
        name: String,
    },
    /// Read a Rojo project and compile every source directory it declares.
    Project {
        /// Path to default.project.json.
        #[arg(long, default_value = "default.project.json")]
        project: PathBuf,
    },
    /// Start the Xlua language server (LSP) over stdio.
    Lsp,
}

#[derive(Clone, Copy, ValueEnum)]
enum Emit {
    /// Plain Luau source (default).
    Luau,
    /// Roblox ModuleScript XML fragment.
    Module,
    /// Roblox Script XML fragment.
    Script,
}

fn main() {
    let cli = Cli::parse();

    if let Some(threads) = cli.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .expect("failed to build thread pool");
    }

    match &cli.command {
        Some(Command::Lsp) => {
            run_lsp();
            return;
        }
        Some(Command::InitProject { name }) => {
            let project = roblox::generate_project(name, "src", "build");
            let text = serde_json::to_string_pretty(&project).expect("serialize project");
            println!("{text}");
            return;
        }
        Some(Command::Project { project }) => {
            compile_project(project, &cli);
            return;
        }
        None => {}
    }

    if cli.paths.is_empty() {
        eprintln!("error: no input files given (try `xlua --help`)");
        std::process::exit(1);
    }

    compile_paths(&cli.paths, &cli);
}

fn run_lsp() {
    // Delegate to the library LSP implementation.
    xlua::lsp::run();
}

fn compile_project(project_path: &Path, cli: &Cli) {
    let project = match roblox::RbxProject::read(project_path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error reading project `{}`: {e}", project_path.display());
            std::process::exit(1);
        }
    };
    let dirs = project.source_dirs();
    if dirs.is_empty() {
        eprintln!("no source directories found in project");
        return;
    }
    let mut all_sources = Vec::new();
    for dir in &dirs {
        if dir.exists() {
            all_sources.extend(compiler::discover_sources(dir));
        }
    }
    if all_sources.is_empty() {
        eprintln!("no .xl files found in project source directories");
        return;
    }
    compile_paths(&all_sources, cli);
}

fn compile_paths(paths: &[PathBuf], cli: &Cli) {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            files.extend(compiler::discover_sources(p));
        } else {
            files.push(p.clone());
        }
    }

    if files.is_empty() {
        eprintln!("no .xl files found");
        return;
    }

    let options = CompileOptions {
        inline_imports: cli.inline,
        ..Default::default()
    };

    let results = compiler::compile_many(&files, &options);

    let mut errors = 0usize;
    for (path, result) in results {
        match result {
            Ok(luau) => {
                if cli.check {
                    println!("ok: {}", path.display());
                    continue;
                }
                let output = match cli.emit {
                    Emit::Luau => luau,
                    Emit::Module => roblox::module_script_xml(&luau),
                    Emit::Script => roblox::script_xml(&luau),
                };
                write_output(&path, &output, cli.out.as_deref(), cli.emit);
            }
            Err(e) => {
                errors += 1;
                eprintln!("error: {}: {e}", path.display());
            }
        }
    }

    if errors > 0 {
        eprintln!("{errors} file(s) failed to compile");
        std::process::exit(1);
    }
}

fn write_output(input: &Path, output: &str, out_dir: Option<&Path>, emit: Emit) {
    let extension = match emit {
        Emit::Luau => "luau",
        Emit::Module | Emit::Script => "rbxmx",
    };

    let out_path = match out_dir {
        Some(dir) => {
            let base = if input.is_absolute() {
                PathBuf::from(input.file_name().unwrap_or_default())
            } else {
                input.to_path_buf()
            };
            let mut p = dir.join(base);
            p.set_extension(extension);
            p
        }
        None => {
            let mut p = input.to_path_buf();
            p.set_extension(extension);
            p
        }
    };

    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&out_path, output) {
        eprintln!("error writing `{}`: {e}", out_path.display());
    } else {
        println!("{} -> {}", input.display(), out_path.display());
    }
}
