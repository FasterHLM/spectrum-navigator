use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("format error: {0}")]
    Format(String),
    #[error("disk full")]
    DiskFull,
    #[error("directory full")]
    DirFull,
    #[error("file too large")]
    TooLarge,
    #[error("image is read-only")]
    ReadOnly,
    /// Another program holds the image file open (Windows sharing violation).
    #[error("Image is in use (close the file)")]
    Busy,
    /// The image file is not the one the caller listed (size or time differs).
    #[error("Image changed on disk")]
    Changed,
    /// The name is taken (an SD image write that never overwrites).
    #[error("exists")]
    Exists,
    /// The user stopped the operation (its progress callback said so).
    #[error("Cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
