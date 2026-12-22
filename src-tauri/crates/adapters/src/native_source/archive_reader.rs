
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

pub(super) struct SourceArchiveReader {
    path: PathBuf,
    file: Option<io::BufReader<File>>,
    position: u64,
}

impl SourceArchiveReader {
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            path: path.to_owned(),
            file: Some(io::BufReader::with_capacity(64 * 1024, File::open(path)?)),
            position: 0,
        })
    }

    fn file(&mut self) -> io::Result<&mut io::BufReader<File>> {
        if self.file.is_none() {
            let mut file = io::BufReader::with_capacity(64 * 1024, File::open(&self.path)?);
            file.seek(SeekFrom::Start(self.position))?;
            self.file = Some(file);
        }
        Ok(self.file.as_mut().expect("file was opened above"))
    }
}

impl Clone for SourceArchiveReader {
    fn clone(&self) -> Self {
        
        Self {
            path: self.path.clone(),
            file: None,
            position: self.position,
        }
    }
}

impl Read for SourceArchiveReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file()?.read(buffer)?;
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for SourceArchiveReader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.position = self.file()?.seek(from)?;
        Ok(self.position)
    }
}
