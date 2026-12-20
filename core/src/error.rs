use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// A git command exited with a non-zero code.
    Git {
        args: String,
        code: i32,
        stderr: String,
    },
    Io(std::io::Error),
    Parse(String),
    NotARepo(String),
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Git { args, code, stderr } => {
                write!(f, "git {} exited with code {}", args, code)?;
                let stderr = stderr.trim();
                if !stderr.is_empty() {
                    write!(f, "\n{}", stderr)?;
                }
                Ok(())
            }
            Error::Io(e) => write!(f, "{}", e),
            Error::Parse(s) => write!(f, "Unexpected git output: {}", s),
            Error::NotARepo(p) => write!(f, "Not a Git repository: {}", p),
            Error::Invalid(s) => write!(f, "{}", s),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
