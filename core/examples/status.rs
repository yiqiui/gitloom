//! Prints what GitLoom sees in a repository: `cargo run -p gitloom-core --example status -- <path>`
use std::path::PathBuf;

use gitloom_core::service::{GitCliService, RepoService};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let svc = GitCliService::new("git");
    match svc.open(&PathBuf::from(path)) {
        Ok(repo) => {
            println!(
                "root={} git_dir={}",
                repo.root.display(),
                repo.git_dir.display()
            );
            match svc.status(&repo) {
                Ok(st) => println!("{st:#?}"),
                Err(e) => println!("status error: {e:?}"),
            }
            match svc.branches(&repo) {
                Ok(b) => println!(
                    "branches={:?} worktrees={}",
                    b.branches.iter().map(|b| &b.name).collect::<Vec<_>>(),
                    b.worktrees.len()
                ),
                Err(e) => println!("branches error: {e:?}"),
            }
        }
        Err(e) => println!("open error: {e:?}"),
    }
}
