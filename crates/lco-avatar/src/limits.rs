//! What a figure's file may hold. A file comes from anywhere, so every number in it is checked
//! against these before anything is allocated for it. They are constants on purpose: no theme, no
//! setting and no file can move them.

/// bytes of the file
pub const FILE: usize = 96 << 20;
/// bytes of its JSON part
pub const JSON: usize = 24 << 20;
/// `{` in the JSON: every one of them becomes a struct of a few hundred bytes (the figures that
/// were looked at have 300 to 7,100)
pub const JSON_OBJECTS: usize = 130_000;
/// values in the JSON (objects, lists and what stands between commas)
pub const JSON_VALUES: usize = 1_500_000;
/// `{` and `[` inside each other
pub const JSON_DEPTH: usize = 64;
/// triangles of a file from outside (a guard against hostile files)
pub const TRIANGLES: usize = 200_000;
pub const VERTICES: usize = 600_000;
/// The figure that is compiled into the program is ours and trusted, so it has its own, larger
/// limits (three times the others): it holds every garment of the wardrobe at once, although only
/// a dressed figure (at most 56,000 triangles, check.py LIMIT) is ever drawn. A file from outside keeps
/// `TRIANGLES` and `VERTICES`.
pub const BUILTIN_TRIANGLES: usize = 600_000;
pub const BUILTIN_VERTICES: usize = 1_800_000;
/// joints after sharing: entries of the palette that at least one vertex really uses
pub const JOINTS: usize = 256;
/// joints that the skins name, before sharing
pub const SKIN_ENTRIES: usize = 65_536;
pub const NODES: usize = 8_192;
pub const MATERIALS: usize = 512;
/// meshes' parts (one draw call each); those that are lines or points count too, though they are
/// not drawn
pub const PARTS: usize = 2_048;
pub const BUFFERS: usize = 64;
/// pictures that a material shows
pub const PICTURES: usize = 64;
/// pixels of a picture's side
pub const PICTURE_SIDE: u32 = 4_096;
/// bytes of all pictures, unpacked to four bytes a pixel
pub const PICTURE_BYTES: usize = 256 << 20;
/// times a JPEG may go over its picture (ten are usual): every time costs as much as the picture is
/// large, and takes no more than a few bytes of the file
pub const PICTURE_LAYERS: usize = 32;
/// lists of codes in a JPEG (a dozen are usual); each is made ready for use, whether it is used or not
pub const PICTURE_TABLES: usize = 64;
/// pictures larger than this are halved after unpacking
pub const PICTURE_KEPT: u32 = 2_048;
pub const CLIPS: usize = 200;
/// seconds
pub const CLIP_SECONDS: f32 = 600.0;
/// tracks of one clip: all of them are looked at for every picture of a figure that moves
pub const CHANNELS: usize = 4_096;
/// things a face does in one clip
pub const ACTS: usize = 64;
/// keys of all tracks of all clips
pub const KEYS: usize = 4_000_000;
/// vertices times shapes, counted for the shapes that a face uses
pub const SHAPE_VALUES: usize = 4_000_000;
pub const EXPRESSIONS: usize = 256;
/// what one expression moves
pub const BINDS: usize = 256;
/// parts and colours a file of our own may name
pub const SETS: usize = 512;
/// characters of a name that is kept
pub const NAME: usize = 64;
/// characters of the credit line
pub const CREDIT: usize = 160;
/// drawn surface in figure heights squared, at rest and in its clips. A dressed figure has 2 to 5;
/// the limit keeps a file with two hundred thousand triangles as large as the figure away from the
/// rasteriser and from the card.
pub const COVER: f32 = 40.0;
/// seconds a job of the worker may take before its thread is left alone
pub const JOB_SECONDS: f64 = 20.0;
/// chains of swinging bones (springs) a file may name
pub const SPRINGS: usize = 128;
/// joints of one chain
pub const SPRING_JOINTS: usize = 64;
/// joints of all chains
pub const SPRING_TOTAL: usize = 1_024;
/// shapes that push the chains away (spheres and capsules)
pub const COLLIDERS: usize = 128;
/// lists of shapes
pub const COLLIDER_GROUPS: usize = 64;
/// shapes in one list
pub const GROUP_COLLIDERS: usize = 32;
/// lists a chain may use
pub const SPRING_GROUPS: usize = 16;
/// shapes one chain looks at (after the lists are put together)
pub const SPRING_COLLIDERS: usize = 32;
/// chain joints times shapes: what one step of all chains tests. A file past it loses its last chains.
pub const SPRING_TESTS: usize = 16_384;
