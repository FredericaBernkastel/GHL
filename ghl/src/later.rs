//! Reads that do not wait for the GPU ([`Universe::read_later`](crate::Universe::read_later)).
//!
//! While a dense grid on the GPU holds the state, a read of cells is a copy on the GPU's queue,
//! behind the epochs already submitted. [`Universe::read_region`](crate::Universe::read_region)
//! waits for it, and so for the whole queue to drain: a front end that reads at every frame keeps
//! the GPU from ever running ahead, and the run loses most of its generations. A [`Later`] is the
//! same copy without the wait: asked for at one frame's cut, it is taken at a later one, when the
//! GPU has reached it, and the epochs submitted after it go on meanwhile. What it reads is the
//! state of the generation it was asked at ([`Later::generation`]), whatever ran since.
//!
//! Where anything else holds the state (the quadtree, the tiles of plain cells, the events, a GPU
//! of another layout), the cells are read at once, as `read_region` reads them, and the `Later` is
//! ready from the start.

use crate::Rect;

/// What a read of cells becomes once they come: the cells themselves, or what is made of them.
type Make<T> = Box<dyn FnOnce(Vec<u8>) -> T + Send>;

/// A read of a rectangle's cells under way, and what is made of them ([`Universe::read_later`],
/// [`Universe::word_later`], [`Universe::lut_footprint_later`]). Polling it never waits; it may be
/// sent to another thread and taken there.
///
/// Taking it is work for the thread that does it: the cells are unpacked there, and what is made of
/// them is made there (some 10 ms for four million cells). On a session's thread it costs a run on the
/// GPU far more than its own time, for the card has nothing to do meanwhile: four times a second
/// 4 % of the generations (2026-12-23), 3 ms thirty times a second half of them (2026-12-27). A front
/// end that reads often takes it on a thread of its own, once [`Later::is_ready`] says that the cells came
/// ([`Later::wait`] before that, on a thread that sent nothing to the GPU's queue itself, waits for
/// everything that is on it).
///
/// [`Universe::read_later`]: crate::Universe::read_later
/// [`Universe::word_later`]: crate::Universe::word_later
/// [`Universe::lut_footprint_later`]: crate::Universe::lut_footprint_later
pub struct Later<T> {
  rect: Rect,
  generation: u64,
  cells: Pending,
  make: Make<T>,
}

/// The cells: read already, or on their way from the GPU.
pub(crate) enum Pending {
  Ready(Vec<u8>),
  /// (boxed: a read under way is larger than the cells' vector)
  #[cfg(feature = "gpu")]
  Gpu(Box<(crate::gpu::GpuContext, crate::gpu::brute::PendingRect)>),
}

impl Pending {
  fn is_done(&self) -> bool {
    match self {
      Pending::Ready(_) => true,
      #[cfg(feature = "gpu")]
      Pending::Gpu(g) => g.1.is_done(&g.0),
    }
  }
}

impl Later<Vec<u8>> {
  pub(crate) fn cells(rect: Rect, generation: u64, cells: Pending) -> Self {
    Later { rect, generation, cells, make: Box::new(|c| c) }
  }
}

impl<T: 'static> Later<T> {
  /// The rectangle read (for a word or a footprint: with the ring of cells around it).
  pub fn rect(&self) -> Rect {
    self.rect
  }

  /// The generation whose cells these are: the universe's when the read was asked for.
  pub fn generation(&self) -> u64 {
    self.generation
  }

  /// Whether the cells came (polls the GPU's device without waiting).
  pub fn is_ready(&self) -> bool {
    self.cells.is_done()
  }

  /// What the cells make, if they came; else the read itself, to be asked again later. Never
  /// waits. Where the GPU's device was lost on the way, the cells are all 0 (the universe goes on
  /// on the host, and the next read is the host's).
  pub fn finish(self) -> Result<T, Self> {
    match self.cells {
      Pending::Ready(cells) => Ok((self.make)(cells)),
      #[cfg(feature = "gpu")]
      Pending::Gpu(mut g) => {
        let (ctx, p) = &mut *g;
        match p.poll(ctx) {
          Some(cells) => Ok((self.make)(cells)),
          None => Err(Later { rect: self.rect, generation: self.generation, cells: Pending::Gpu(g), make: self.make }),
        }
      }
    }
  }

  /// What the cells make, waiting for them where they did not come yet: a synchronous read after
  /// all.
  pub fn wait(self) -> T {
    match self.cells {
      Pending::Ready(cells) => (self.make)(cells),
      #[cfg(feature = "gpu")]
      Pending::Gpu(mut g) => {
        let (ctx, p) = &mut *g;
        (self.make)(p.wait(ctx))
      }
    }
  }

  /// The same read, made into something else once it comes.
  pub fn map<U: 'static>(self, f: impl FnOnce(T) -> U + Send + 'static) -> Later<U> {
    let make = self.make;
    Later { rect: self.rect, generation: self.generation, cells: self.cells, make: Box::new(move |c| f(make(c))) }
  }
}

impl<T> std::fmt::Debug for Later<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let ready = match &self.cells {
      Pending::Ready(_) => "read",
      #[cfg(feature = "gpu")]
      Pending::Gpu(_) => "on the GPU's queue",
    };
    f.debug_struct("Later").field("rect", &self.rect).field("generation", &self.generation).field("cells", &ready).finish()
  }
}
