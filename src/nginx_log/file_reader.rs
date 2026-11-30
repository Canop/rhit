use {
    crate::*,
    flate2::bufread::GzDecoder,
    std::{
        fs::File,
        io::{self, BufRead, BufReader, Read, Write},
        path::{Path, PathBuf},
        sync::mpsc::{self, Receiver, SyncSender},
        thread,
    },
    termimad::{
        crossterm::{
            cursor,
            style::{style, Color, Print, PrintStyledContent, Stylize},
            terminal::{Clear, ClearType},
            queue,
            tty::IsTty,
        },
        ProgressBar,
    },
};

/// Capacity of the buffers used to read log files
const BUFFER_CAPACITY: usize = 256 * 1024;

/// Max number of chunks waiting to be parsed
const CHUNK_COUNT: usize = 128;

/// What the reading thread sends to the parsing one, for each file
/// in order: data chunks, then the end of the file
enum Chunk {
    Data(Vec<u8>),
    End(io::Result<()>),
}

/// Read (and decompress when needed) the files, sending their content
/// as chunks of bytes
fn read_files(
    paths: &[PathBuf],
    chunks: SyncSender<Chunk>,
) {
    for path in paths {
        let mut reader: Box<dyn Read> = match File::open(path) {
            Ok(file) if path.extension().and_then(|e| e.to_str()) == Some("gz") => {
                Box::new(GzDecoder::new(BufReader::with_capacity(BUFFER_CAPACITY, file)))
            }
            Ok(file) => Box::new(file),
            Err(e) => {
                if chunks.send(Chunk::End(Err(e))).is_err() {
                    return;
                }
                continue;
            }
        };
        let end = loop {
            match read_chunk(&mut reader) {
                Ok(Some(buf)) => {
                    if chunks.send(Chunk::Data(buf)).is_err() {
                        return; // the parsing thread stopped
                    }
                }
                Ok(None) => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        if chunks.send(Chunk::End(end)).is_err() {
            return;
        }
    }
}

/// Read a chunk of up to `BUFFER_CAPACITY` bytes, or `None` at the end of the reader
fn read_chunk(reader: &mut dyn Read) -> io::Result<Option<Vec<u8>>> {
    let mut buf = vec![0; BUFFER_CAPACITY];
    let mut len = 0;
    while len < BUFFER_CAPACITY {
        match reader.read(&mut buf[len..]) {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    if len == 0 {
        return Ok(None);
    }
    buf.truncate(len);
    Ok(Some(buf))
}

pub fn get_file_first_date(path: &Path) -> Result<Option<Date>, RhitError> {
    debug!("reading date in file {:?}", path);
    let file = File::open(path)?;
    if path.extension().and_then(|e| e.to_str()) == Some("gz") {
        let file = BufReader::new(file);
        read_first_date(GzDecoder::new(file))
    } else {
        read_first_date(file)
    }
}
fn read_first_date<R: Read>(file: R) -> Result<Option<Date>, RhitError> {
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    // a log file may contain non log lines, for example when
    // logrotate added its own traces.
    // See https://github.com/Canop/rhit/issues/8
    // We'll try up to 3 lines
    for _ in 0..3 {
        let len = reader.read_line(&mut line)?;
        if len < 20 {
            if len == 0 { // EOF
                return Ok(None);
            }
            debug!("line too short"); // doesn't contain a log
            continue;
        }
        match FullLogLine::parse(&line) {
            Ok(l) => {
                return Ok(Some(l.date()));
            }
            _ => {
                debug!("skipping line {:?}", line);
            }
        }
        line.clear();
    }
    Ok(None)
}

pub struct FileReader<'c, C>
where
    C: LineConsumer
{
    roots: Box<[PathBuf]>,
    filterer: Filterer,
    consumer: &'c mut C,
    paths: Vec<PathBuf>,
    stop_on_error: bool,
    silent: bool,
}


impl<'c, C: LineConsumer> FileReader<'c, C> {
    pub fn new(
        paths: &[PathBuf],
        args: &args::Args,
        consumer: &'c mut C,
    ) -> Result<Self, RhitError> {
        let check_names = !args.no_name_check;
        let roots = paths.to_vec().into_boxed_slice();
        let ff = FileFinder::new(&roots, check_names);
        let mut dated_files = time!(ff.dated_files())?;
        if dated_files.is_empty() {
            return Err(RhitError::NoLogFileFound);
        }
        let first_date = dated_files[0].0;
        let last_date = dated_files[dated_files.len()-1].0; // last first date
        let filterer = Filterer::new(args, first_date, last_date)?;
        let paths: Vec<PathBuf> = dated_files.drain(..).map(|df| df.1).collect();
        let stop_on_error = check_names;
        let silent = if args.silent_load {
            true
        } else if args.output != Output::Tables && std::io::stdout().is_tty() {
            // if we dump many lines to the terminal, the progress bar is
            // at best flown away
            true
        } else {
            false
        };
        consumer.start_eating(first_date);
        Ok(Self {
            roots,
            filterer,
            consumer,
            paths,
            stop_on_error,
            silent,
        })
    }
    pub fn filterer(self) -> Filterer {
        self.filterer
    }
    pub fn read_all_files(
        &mut self,
    ) -> Result<(), RhitError> {
        let total =  self.paths.len();
        let mut done = 0;
        if !self.silent {
            print_progress(0, total)?;
        }
        let paths = std::mem::take(&mut self.paths);
        thread::scope(|scope| -> Result<(), RhitError> {
            let (chunks_sender, chunks) = mpsc::sync_channel(CHUNK_COUNT);
            scope.spawn(|| read_files(&paths, chunks_sender));
            for path in &paths {
                if let Err(e) = self.parse_file(path, &chunks) {
                    if self.stop_on_error {
                        return Err(e);
                    } else {
                        warn!("Error while reading file: {}", e);
                    }
                }
                done += 1;
                if !self.silent {
                    print_progress(done, total)?;
                }
            }
            Ok(())
        })?;
        if !self.silent {
            clear_progress()?;
        }
        self.consumer.end_eating();
        if !self.silent {
            // if we're here, total, which is the count of log files, is at least 1
            let roots_string = if self.roots.len() == 1 {
                format!("{:?}", self.roots[0])
            } else {
                format!("{:?}", self.roots)
            };
            eprintln!(
                "I've read {} file{} in {}",
                total,
                if total > 1 { "s" } else { "" },
                roots_string,
            );
        }
        Ok(())
    }
    /// Parse the lines of a file, received as chunks from the reading thread
    fn parse_file(
        &mut self,
        path: &Path,
        chunks: &Receiver<Chunk>,
    ) -> Result<(), RhitError> {
        debug!("reading file {:?}", path);
        let mut errors = 0;
        // a line split between two chunks
        let mut carry = Vec::new();
        loop {
            let Ok(chunk) = chunks.recv() else {
                return Ok(()); // the reading thread stopped
            };
            let buf = match chunk {
                Chunk::Data(buf) => buf,
                Chunk::End(end) => {
                    if !carry.is_empty() {
                        self.parse_line(&carry, &mut errors);
                    }
                    if errors > 0 {
                        warn!("{} errors in {:?}", errors, path);
                    }
                    return Ok(end?);
                }
            };
            let mut start = 0;
            if !carry.is_empty() {
                let Some(i) = memchr::memchr(b'\n', &buf) else {
                    carry.extend_from_slice(&buf);
                    continue;
                };
                carry.extend_from_slice(&buf[..=i]);
                self.parse_line(&carry, &mut errors);
                carry.clear();
                start = i + 1;
            }
            while let Some(i) = memchr::memchr(b'\n', &buf[start..]) {
                let end = start + i + 1;
                self.parse_line(&buf[start..end], &mut errors);
                start = end;
            }
            carry.extend_from_slice(&buf[start..]);
        }
    }
    /// Parse a line, including its ending newline if any,
    /// and give it to the consumer
    fn parse_line(&mut self, line: &[u8], errors: &mut usize) {
        let result = std::str::from_utf8(line)
            .map_err(|_| "invalid UTF-8".to_string())
            .and_then(|line| {
                FullLogLine::parse(line)
                    .map(|log_line| (line, log_line))
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok((line, log_line)) => {
                let filtered_out = !self.filterer.accepts(&log_line);
                self.consumer.eat_line(&log_line, line, filtered_out);
            }
            Err(e) => {
                let line = String::from_utf8_lossy(line);
                // we only log the first error
                match *errors {
                    0 => warn!("{} in {}", e, line),
                    1 => {
                        warn!("logging other errors in this file as debug only");
                        debug!("{} in {}", e, line);
                    }
                    _ => {
                        debug!("{} in {}", e, line);
                    }
                }
                *errors += 1;
            }
        }
    }
}

fn print_progress(done: usize, total: usize) -> Result<(), RhitError> {
    let width = 40;
    let p = ProgressBar::new(done as f32 / (total as f32), width);
    let s = format!("{:width$}", p, width=width);
    let mut stderr = io::stderr();
    queue!(stderr, cursor::SavePosition)?;
    queue!(stderr, Clear(ClearType::CurrentLine))?;
    queue!(stderr, Print(format!("{:>4} / {} ", done, total)))?;
    queue!(stderr, PrintStyledContent(style(s).with(Color::Yellow).on(Color::DarkMagenta)))?;
    queue!(stderr, cursor::RestorePosition)?;
    stderr.flush()?;
    Ok(())
}

fn clear_progress() -> Result<(), RhitError> {
    let mut stderr = io::stderr();
    queue!(stderr, cursor::SavePosition)?;
    queue!(stderr, Clear(ClearType::CurrentLine))?;
    queue!(stderr, cursor::RestorePosition)?;
    stderr.flush()?;
    Ok(())
}
