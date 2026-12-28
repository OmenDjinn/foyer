//! Why a file was not taken. One plain sentence each, never a file name and never a word out of the
//! file.

/// What was wrong with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refused {
    /// not there, or it cannot be opened
    Gone,
    /// a folder, a link out of the folder, a pipe
    NotAFile,
    TooLarge,
    /// not binary glTF 2.0
    NotGltf,
    /// shorter than it says
    CutOff,
    /// the JSON part is broken or breaks the rules of glTF
    Broken,
    /// the JSON part is larger than any figure needs
    TooMuchText,
    /// it needs an extension that is not read here
    Extension,
    /// it points at other files
    OtherFiles,
    /// a number is not a number, or an index points outside
    Numbers,
    /// its nodes form a loop, or one has two parents
    Loop,
    NoMesh,
    Triangles,
    Vertices,
    Joints,
    Nodes,
    Parts,
    Shapes,
    Pictures,
    PictureSize,
    PictureBroken,
    Clips,
    ClipKeys,
    /// its triangles cover far more than a figure does
    Cover,
    /// reading it was stopped from outside (it took too long)
    Stopped,
    /// the reader failed (a panic that was caught)
    Failed,
}

impl Refused {
    /// For the user, next to the name he gave the figure.
    pub fn sentence(self) -> &'static str {
        match self {
            Refused::Gone => "The file could not be opened.",
            Refused::NotAFile => "This is not a file in the figures folder.",
            Refused::TooLarge => "The file is larger than 96 MB.",
            Refused::NotGltf => "The file is not a GLB or VRM file.",
            Refused::CutOff => "The file is cut off.",
            Refused::Broken => "The file is damaged.",
            Refused::TooMuchText => "The file describes far more than a figure needs.",
            Refused::Extension => "The file needs an extension that is not supported.",
            Refused::OtherFiles => "The file refers to other files; only files in one piece work.",
            Refused::Numbers => "The file holds numbers that make no sense.",
            Refused::Loop => "The file's skeleton is tied in a loop.",
            Refused::NoMesh => "There is no figure in the file.",
            Refused::Triangles => "The figure has more than 200,000 triangles.",
            Refused::Vertices => "The figure has more than 600,000 points.",
            Refused::Joints => "The figure has more than 256 joints.",
            Refused::Nodes => "The file has more than 8,192 nodes.",
            Refused::Parts => "The figure is made of too many parts or materials.",
            Refused::Shapes => "The figure's face has too many shapes.",
            Refused::Pictures => {
                "The figure's pictures need more than 256 MB, or there are more than 64."
            }
            Refused::PictureSize => "A picture of the figure is larger than 4096 pixels.",
            Refused::PictureBroken => "A picture of the figure cannot be read.",
            Refused::Clips => "The file has more than 200 clips, or one longer than ten minutes.",
            Refused::ClipKeys => "A clip of the figure is damaged or has too many keys.",
            Refused::Cover => "The figure's surface is far larger than a figure's.",
            Refused::Stopped => "Reading the file took too long.",
            Refused::Failed => "The file could not be read.",
        }
    }

    pub const ALL: [Refused; 26] = [
        Refused::Gone,
        Refused::NotAFile,
        Refused::TooLarge,
        Refused::NotGltf,
        Refused::CutOff,
        Refused::Broken,
        Refused::TooMuchText,
        Refused::Extension,
        Refused::OtherFiles,
        Refused::Numbers,
        Refused::Loop,
        Refused::NoMesh,
        Refused::Triangles,
        Refused::Vertices,
        Refused::Joints,
        Refused::Nodes,
        Refused::Parts,
        Refused::Shapes,
        Refused::Pictures,
        Refused::PictureSize,
        Refused::PictureBroken,
        Refused::Clips,
        Refused::ClipKeys,
        Refused::Cover,
        Refused::Stopped,
        Refused::Failed,
    ];
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.sentence())
    }
}

/// A flag that ends long work from outside. Every loop over something a file says asks it.
#[derive(Clone, Debug)]
pub struct Stop(std::sync::Arc<std::sync::atomic::AtomicU32>);

/// asked as often as one likes, it does not end by itself
const NEVER: u32 = u32::MAX;

impl Default for Stop {
    fn default() -> Stop {
        Stop::new()
    }
}

impl Stop {
    pub fn new() -> Stop {
        Stop::after(NEVER)
    }
    /// One that is asked `n` times and then ends the work: the tests go to every place that asks.
    pub fn after(n: u32) -> Stop {
        Stop(std::sync::Arc::new(n.into()))
    }
    pub fn stop(&self) {
        self.0.store(0, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn stopped(&self) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        match self.0.load(Relaxed) {
            0 => true,
            NEVER => false,
            n => {
                // when somebody said stop in between, that stays
                let _ = self.0.compare_exchange(n, n - 1, Relaxed, Relaxed);
                false
            }
        }
    }
    /// how often it can still be asked
    pub fn left(&self) -> u32 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn ok(&self) -> Result<(), Refused> {
        if self.stopped() {
            Err(Refused::Stopped)
        } else {
            Ok(())
        }
    }
}
