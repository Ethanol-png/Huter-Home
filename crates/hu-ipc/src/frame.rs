use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::time::timeout;

/// The largest request, in bytes. Real ones are a few hundred bytes.
pub const MAX_REQUEST: usize = 64 * 1024;
/// The largest reply. The undo history is the longest.
pub const MAX_REPLY: usize = 4 * 1024 * 1024;

/// How long one side waits for the other to finish a message it started.
pub(crate) const MESSAGE_TIME: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("the message is too long")]
    TooLong,
    #[error("the message took too long to arrive")]
    TooSlow,
    #[error("the message can't be read: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Reads one message: its length in four bytes, smallest first, and then that
/// many bytes of JSON. `patience` is how long to wait for it to begin.
pub(crate) async fn read_bytes(
    stream: &mut (impl AsyncRead + Unpin),
    limit: usize,
    patience: Duration,
) -> Result<Vec<u8>, FrameError> {
    let first = timeout(patience, stream.read_u8()).await.map_err(|_| FrameError::TooSlow)??;
    let rest = async {
        let mut length = [first, 0, 0, 0];
        stream.read_exact(&mut length[1..]).await?;
        let length = u32::from_le_bytes(length) as usize;
        if length > limit {
            return Err(FrameError::TooLong);
        }
        let mut bytes = Vec::new();
        // The buffer grows with what arrives, not with what was announced.
        stream.take(length as u64).read_to_end(&mut bytes).await?;
        if bytes.len() < length {
            return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
        }
        Ok(bytes)
    };
    timeout(MESSAGE_TIME, rest).await.map_err(|_| FrameError::TooSlow)?
}

pub(crate) fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, FrameError> {
    Ok(serde_json::from_slice(bytes)?)
}

pub(crate) async fn write(
    stream: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
    limit: usize,
) -> Result<(), FrameError> {
    let json = serde_json::to_vec(message)?;
    if json.len() > limit {
        return Err(FrameError::TooLong);
    }
    let mut bytes = (json.len() as u32).to_le_bytes().to_vec();
    bytes.extend(json);
    let write = async {
        stream.write_all(&bytes).await?;
        stream.flush().await
    };
    Ok(timeout(MESSAGE_TIME, write).await.map_err(|_| FrameError::TooSlow)??)
}
