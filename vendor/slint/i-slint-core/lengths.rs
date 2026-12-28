// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

use crate::BorderRadius;
use crate::Coord;
/// This type is used as a tagging type for use with [`euclid::Scale`] to convert
/// between physical and logical pixels.
pub struct PhysicalPx;

/// This type is used as a tagging type for use with [`euclid::Scale`] to convert
/// between physical and logical pixels.
pub struct LogicalPx;
pub type LogicalLength = euclid::Length<Coord, LogicalPx>;
pub type LogicalRect = euclid::Rect<Coord, LogicalPx>;
pub type LogicalPoint = euclid::Point2D<Coord, LogicalPx>;
pub type LogicalSize = euclid::Size2D<Coord, LogicalPx>;
pub type LogicalVector = euclid::Vector2D<Coord, LogicalPx>;
pub type LogicalBorderRadius = BorderRadius<Coord, LogicalPx>;
pub type PhysicalBorderRadius = BorderRadius<f32, PhysicalPx>;

pub type ScaleFactor = euclid::Scale<f32, LogicalPx, PhysicalPx>;

/// The transform from one item coordinate system to another.
///
/// A plane projective transform (a homography), so that it can hold the perspective of
/// `transform-rotation-x`, `transform-rotation-y` and `transform-translate-z`.
/// Like euclid's `Transform2D`, whose names this follows, it works with row vectors:
/// `[x y 1] * M`, with `(m13, m23, m33)` the third column, which is `(0, 0, 1)` when the
/// transform is affine. Affine transforms go through euclid, and give the same numbers as
/// the `Transform2D` this type was before.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct ItemTransform {
    pub m11: f32,
    pub m12: f32,
    pub m13: f32,
    pub m21: f32,
    pub m22: f32,
    pub m23: f32,
    pub m31: f32,
    pub m32: f32,
    pub m33: f32,
}

type AffineTransform = euclid::Transform2D<f32, LogicalPx, LogicalPx>;

impl Default for ItemTransform {
    fn default() -> Self {
        Self::identity()
    }
}

impl From<AffineTransform> for ItemTransform {
    fn from(t: AffineTransform) -> Self {
        Self {
            m11: t.m11,
            m12: t.m12,
            m13: 0.,
            m21: t.m21,
            m22: t.m22,
            m23: 0.,
            m31: t.m31,
            m32: t.m32,
            m33: 1.,
        }
    }
}

/// The four numbers of `transform-rotation-x`, `transform-rotation-y`,
/// `transform-translate-z` and `transform-perspective`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rotation3D {
    /// The angle around the horizontal axis, positive when the top edge goes away from the viewer.
    pub rotation_x: euclid::Angle<f32>,
    /// The angle around the vertical axis, positive when the right edge goes away from the viewer.
    pub rotation_y: euclid::Angle<f32>,
    /// The movement towards the viewer.
    pub translate_z: f32,
    /// The distance of the viewer; there is no perspective when it isn't positive.
    pub perspective: f32,
}

impl Rotation3D {
    /// Whether this leaves everything where it is.
    pub fn is_none(&self) -> bool {
        self.rotation_x.radians == 0.
            && self.rotation_y.radians == 0.
            && (self.translate_z == 0. || self.perspective.is_nan() || self.perspective <= 0.)
    }
}

impl ItemTransform {
    /// What lies at or behind the viewer, at a depth of less than this, isn't projected.
    /// Skia draws from the same depth on (`SkPathPriv::kW0PlaneDistance`).
    const MIN_W: f32 = 1. / 16384.;
    /// Further out than any window, yet harmless in computations.
    const FAR: f32 = 1e7;

    /// The transform that does nothing.
    pub const fn identity() -> Self {
        Self::translation(0., 0.)
    }

    /// Moves by `x` and `y`.
    pub const fn translation(x: f32, y: f32) -> Self {
        Self { m11: 1., m12: 0., m13: 0., m21: 0., m22: 1., m23: 0., m31: x, m32: y, m33: 1. }
    }

    /// Maps every point far away, where no item is.
    pub const fn nowhere() -> Self {
        Self {
            m11: 0.,
            m12: 0.,
            m13: 0.,
            m21: 0.,
            m22: 0.,
            m23: 0.,
            m31: -Self::FAR,
            m32: -Self::FAR,
            m33: 1.,
        }
    }

    /// Whether there is no perspective in this transform.
    pub fn is_affine(&self) -> bool {
        (self.m13, self.m23, self.m33) == (0., 0., 1.)
    }

    /// Whether this transform only moves.
    pub fn is_translation(&self) -> bool {
        (self.m11, self.m12, self.m21, self.m22) == (1., 0., 0., 1.) && self.is_affine()
    }

    /// The transform of a plane that turns in space: `in_plane` first, which leaves the point
    /// `origin` in the plane at (0, 0), then the rotations around `origin`, then the move along
    /// the z axis, and then the perspective with its vanishing point at `perspective_origin`.
    pub fn from_rotation_3d(
        in_plane: AffineTransform,
        r: Rotation3D,
        origin: euclid::Point2D<f32, LogicalPx>,
        perspective_origin: euclid::Point2D<f32, LogicalPx>,
    ) -> Self {
        let (sin_x, cos_x) = r.rotation_x.sin_cos();
        let (sin_y, cos_y) = r.rotation_y.sin_cos();
        // Where a point (a, b, 0) goes: x = a cos_y, y = b cos_x + a sin_y sin_x,
        // z = b sin_x - a sin_y cos_x + translate_z.
        let column = |a: f32, b: f32| (a * cos_y, b * cos_x + a * sin_y * sin_x);
        let depth = |a: f32, b: f32| b * sin_x - a * sin_y * cos_x;
        let (m11, m12) = column(in_plane.m11, in_plane.m12);
        let (m21, m22) = column(in_plane.m21, in_plane.m22);
        let (m31, m32) = column(in_plane.m31, in_plane.m32);
        let turned = Self {
            m11,
            m12,
            m13: 0.,
            m21,
            m22,
            m23: 0.,
            m31: m31 + origin.x,
            m32: m32 + origin.y,
            m33: 1.,
        };
        if r.perspective.is_nan() || r.perspective <= 0. {
            return turned;
        }
        let w = |z: f32| -z / r.perspective;
        let w = [
            w(depth(in_plane.m11, in_plane.m12)),
            w(depth(in_plane.m21, in_plane.m22)),
            1. + w(depth(in_plane.m31, in_plane.m32) + r.translate_z),
        ];
        // x' = p + (x - p) / w, with the homogeneous coordinates x - p + p w and w
        let p = perspective_origin;
        Self {
            m11: turned.m11 + p.x * w[0],
            m12: turned.m12 + p.y * w[0],
            m13: w[0],
            m21: turned.m21 + p.x * w[1],
            m22: turned.m22 + p.y * w[1],
            m23: w[1],
            m31: turned.m31 - p.x + p.x * w[2],
            m32: turned.m32 - p.y + p.y * w[2],
            m33: w[2],
        }
    }

    /// The affine transform that maps the middle of each side of `rect` as close as possible to
    /// where this transform maps its corners (the least squares fit over the four corners).
    /// This is what a renderer without perspective draws.
    pub fn affine_fit(&self, rect: euclid::Rect<f32, LogicalPx>) -> Self {
        if self.is_affine() {
            return *self;
        }
        if rect.is_empty() {
            return Self::translation(0., 0.);
        }
        let [a, b, c, d] = [
            rect.origin,
            euclid::point2(rect.max_x(), rect.min_y()),
            euclid::point2(rect.max_x(), rect.max_y()),
            euclid::point2(rect.min_x(), rect.max_y()),
        ]
        .map(|p| self.transform_point(p).to_vector());
        let along_x = ((b + c) - (a + d)) / (2. * rect.width());
        let along_y = ((c + d) - (a + b)) / (2. * rect.height());
        let center = (a + b + c + d) / 4.;
        let middle = rect.center();
        AffineTransform::new(
            along_x.x,
            along_x.y,
            along_y.x,
            along_y.y,
            center.x - middle.x * along_x.x - middle.y * along_y.x,
            center.y - middle.x * along_x.y - middle.y * along_y.y,
        )
        .into()
    }

    fn affine(&self) -> AffineTransform {
        AffineTransform::new(self.m11, self.m12, self.m21, self.m22, self.m31, self.m32)
    }

    /// Like [`euclid::Transform2D::cast`]; there is only one unit this can be cast to.
    pub fn cast(self) -> Self {
        self
    }

    /// This transform, and then `next`.
    #[must_use]
    pub fn then(&self, next: &Self) -> Self {
        if self.is_affine() && next.is_affine() {
            return self.affine().then(&next.affine()).into();
        }
        let row = |a: f32, b: f32, c: f32| {
            [
                a * next.m11 + b * next.m21 + c * next.m31,
                a * next.m12 + b * next.m22 + c * next.m32,
                a * next.m13 + b * next.m23 + c * next.m33,
            ]
        };
        let [m11, m12, m13] = row(self.m11, self.m12, self.m13);
        let [m21, m22, m23] = row(self.m21, self.m22, self.m23);
        let [m31, m32, m33] = row(self.m31, self.m32, self.m33);
        Self { m11, m12, m13, m21, m22, m23, m31, m32, m33 }
    }

    /// This transform, and then a move.
    #[must_use]
    pub fn then_translate(&self, v: euclid::Vector2D<f32, LogicalPx>) -> Self {
        if self.is_affine() {
            return self.affine().then_translate(v).into();
        }
        self.then(&Self::translation(v.x, v.y))
    }

    /// A move, and then this transform.
    #[must_use]
    pub fn pre_translate(&self, v: euclid::Vector2D<f32, LogicalPx>) -> Self {
        if self.is_affine() {
            return self.affine().pre_translate(v).into();
        }
        Self::translation(v.x, v.y).then(self)
    }

    /// A rotation, and then this transform.
    #[must_use]
    pub fn pre_rotate(&self, angle: euclid::Angle<f32>) -> Self {
        if self.is_affine() {
            return self.affine().pre_rotate(angle).into();
        }
        Self::from(AffineTransform::rotation(angle)).then(self)
    }

    /// A scale, and then this transform.
    #[must_use]
    pub fn pre_scale(&self, x: f32, y: f32) -> Self {
        if self.is_affine() {
            return self.affine().pre_scale(x, y).into();
        }
        Self::from(AffineTransform::scale(x, y)).then(self)
    }

    /// `None` when this transform flattens the plane to a line, such as a panel seen edge on.
    #[must_use]
    pub fn inverse(&self) -> Option<Self> {
        if self.is_affine() {
            return self.affine().inverse().map(Into::into);
        }
        let cofactor = |a: f32, b: f32, c: f32, d: f32| a as f64 * d as f64 - b as f64 * c as f64;
        let c11 = cofactor(self.m22, self.m23, self.m32, self.m33);
        let c12 = cofactor(self.m23, self.m21, self.m33, self.m31);
        let c13 = cofactor(self.m21, self.m22, self.m31, self.m32);
        let det = self.m11 as f64 * c11 + self.m12 as f64 * c12 + self.m13 as f64 * c13;
        let scale = 1. / det;
        if !scale.is_finite() {
            return None;
        }
        let inverse = Self {
            m11: (c11 * scale) as f32,
            m12: (cofactor(self.m13, self.m12, self.m33, self.m32) * scale) as f32,
            m13: (cofactor(self.m12, self.m13, self.m22, self.m23) * scale) as f32,
            m21: (c12 * scale) as f32,
            m22: (cofactor(self.m11, self.m13, self.m31, self.m33) * scale) as f32,
            m23: (cofactor(self.m13, self.m11, self.m23, self.m21) * scale) as f32,
            m31: (c13 * scale) as f32,
            m32: (cofactor(self.m12, self.m11, self.m32, self.m31) * scale) as f32,
            m33: (cofactor(self.m11, self.m12, self.m21, self.m22) * scale) as f32,
        };
        inverse.is_finite().then_some(inverse)
    }

    /// Whether every number of this transform is one.
    pub fn is_finite(&self) -> bool {
        [
            self.m11, self.m12, self.m13, self.m21, self.m22, self.m23, self.m31, self.m32,
            self.m33,
        ]
        .iter()
        .all(|m| m.is_finite())
    }

    /// How far in front of the viewer the point lies, 1 for what keeps its size.
    fn w(&self, p: euclid::Point2D<f32, LogicalPx>) -> f32 {
        p.x * self.m13 + p.y * self.m23 + self.m33
    }

    /// The point `p` after this transform, far away when that isn't in front of the viewer.
    pub fn transform_point(
        &self,
        p: euclid::Point2D<f32, LogicalPx>,
    ) -> euclid::Point2D<f32, LogicalPx> {
        if self.is_affine() {
            return self.affine().transform_point(p);
        }
        let w = self.w(p);
        if w.is_nan() || w < Self::MIN_W {
            return euclid::point2(-Self::FAR, -Self::FAR);
        }
        euclid::point2(
            ((p.x * self.m11 + p.y * self.m21 + self.m31) / w).clamp(-Self::FAR, Self::FAR),
            ((p.x * self.m12 + p.y * self.m22 + self.m32) / w).clamp(-Self::FAR, Self::FAR),
        )
    }

    /// The vector `v`, put at (0, 0), after this transform.
    pub fn transform_vector(
        &self,
        v: euclid::Vector2D<f32, LogicalPx>,
    ) -> euclid::Vector2D<f32, LogicalPx> {
        if self.is_affine() {
            return self.affine().transform_vector(v);
        }
        self.transform_point(v.to_point()) - self.transform_point(Default::default())
    }

    /// The smallest rectangle around `rect` after this transform.
    /// Parts of it behind the viewer don't count, as they aren't drawn.
    pub fn outer_transformed_rect(
        &self,
        rect: &euclid::Rect<f32, LogicalPx>,
    ) -> euclid::Rect<f32, LogicalPx> {
        if self.is_affine() {
            return self.affine().outer_transformed_rect(rect);
        }
        let corners = [
            rect.origin,
            euclid::point2(rect.max_x(), rect.min_y()),
            euclid::point2(rect.max_x(), rect.max_y()),
            euclid::point2(rect.min_x(), rect.max_y()),
        ];
        let mut bounds: Option<euclid::Box2D<f32, LogicalPx>> = None;
        let mut add = |p: euclid::Point2D<f32, LogicalPx>| {
            let p = euclid::Box2D::new(p, p);
            bounds = Some(bounds.map_or(p, |b| euclid::Box2D {
                min: b.min.min(p.min),
                max: b.max.max(p.max),
            }));
        };
        // A little more than what `transform_point` accepts, against rounding errors
        const MIN_W: f32 = 2. * ItemTransform::MIN_W;
        for (i, p) in corners.into_iter().enumerate() {
            let next = corners[(i + 1) % 4];
            let (w, w_next) = (self.w(p), self.w(next));
            if w >= MIN_W {
                add(self.transform_point(p));
            }
            if (w >= MIN_W) != (w_next >= MIN_W) {
                let t = (MIN_W - w) / (w_next - w);
                add(self.transform_point(p + (next - p) * t));
            }
        }
        bounds.map(|b| b.to_rect()).unwrap_or_default()
    }
}

pub trait SizeLengths {
    type LengthType;
    fn width_length(&self) -> Self::LengthType;
    fn height_length(&self) -> Self::LengthType;
}

impl<T: Copy, U> SizeLengths for euclid::Size2D<T, U> {
    type LengthType = euclid::Length<T, U>;
    fn width_length(&self) -> Self::LengthType {
        euclid::Length::new(self.width)
    }
    fn height_length(&self) -> Self::LengthType {
        euclid::Length::new(self.height)
    }
}

pub trait PointLengths {
    type LengthType;
    fn x_length(&self) -> Self::LengthType;
    fn y_length(&self) -> Self::LengthType;
}

impl<T: Copy, U> PointLengths for euclid::Point2D<T, U> {
    type LengthType = euclid::Length<T, U>;
    fn x_length(&self) -> Self::LengthType {
        euclid::Length::new(self.x)
    }
    fn y_length(&self) -> Self::LengthType {
        euclid::Length::new(self.y)
    }
}

impl<T: Copy, U> PointLengths for euclid::Vector2D<T, U> {
    type LengthType = euclid::Length<T, U>;
    fn x_length(&self) -> Self::LengthType {
        euclid::Length::new(self.x)
    }
    fn y_length(&self) -> Self::LengthType {
        euclid::Length::new(self.y)
    }
}

pub trait RectLengths {
    type SizeType;
    type LengthType;
    fn size_length(&self) -> Self::SizeType;
    fn width_length(&self) -> Self::LengthType;
    fn height_length(&self) -> Self::LengthType;
    /// The typed horizontal range, unlike euclid's unitless [`euclid::Rect::x_range`].
    fn x_length_range(&self) -> core::ops::Range<Self::LengthType>;
}

impl<T: Copy + core::ops::Add<Output = T>, U> RectLengths for euclid::Rect<T, U> {
    type LengthType = euclid::Length<T, U>;
    type SizeType = euclid::Size2D<T, U>;
    fn size_length(&self) -> Self::SizeType {
        euclid::Size2D::new(self.size.width, self.size.height)
    }
    fn width_length(&self) -> Self::LengthType {
        self.size_length().width_length()
    }
    fn height_length(&self) -> Self::LengthType {
        self.size_length().height_length()
    }
    fn x_length_range(&self) -> core::ops::Range<Self::LengthType> {
        self.origin.x_length()..self.origin.x_length() + self.width_length()
    }
}

/// Convert from the api size to the internal size
/// (This doesn't use the `From` trait because it would expose the conversion to euclid in the public API)
pub fn logical_size_from_api(size: crate::api::LogicalSize) -> LogicalSize {
    size.to_euclid()
}

pub fn logical_point_from_api(position: crate::api::LogicalPosition) -> LogicalPoint {
    position.to_euclid()
}

pub fn logical_position_to_api(pos: LogicalPoint) -> crate::api::LogicalPosition {
    crate::api::LogicalPosition::from_euclid(pos)
}

pub fn logical_size_to_api(size: LogicalSize) -> crate::api::LogicalSize {
    crate::api::LogicalSize::from_euclid(size)
}

/// Four distances from the edges of a rectangle represented in the coordinate space of logical pixels.
#[derive(Debug, Default, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(C)]
pub struct LogicalEdges {
    /// The top distance in logical pixels.
    pub top: f32,
    /// The bottom distance in logical pixels.
    pub bottom: f32,
    /// The left distance in logical pixels.
    pub left: f32,
    /// The right distance in logical pixels.
    pub right: f32,
}

impl From<LogicalEdges> for crate::items::Edges {
    fn from(edges: LogicalEdges) -> Self {
        Self {
            left: edges.left as Coord,
            top: edges.top as Coord,
            right: edges.right as Coord,
            bottom: edges.bottom as Coord,
        }
    }
}

impl LogicalEdges {
    /// Construct a new logical edges struct from the given border values, that are assumed to be
    /// in the logical coordinate space.
    pub const fn new(top: f32, bottom: f32, left: f32, right: f32) -> Self {
        Self { top, bottom, left, right }
    }

    /// Converts the top edge to logical pixels.
    #[inline]
    pub const fn top(&self) -> LogicalLength {
        LogicalLength::new(self.top as crate::Coord)
    }
    /// Converts the bottom edge to logical pixels.
    #[inline]
    pub const fn bottom(&self) -> LogicalLength {
        LogicalLength::new(self.bottom as crate::Coord)
    }
    /// Converts the left edge to logical pixels.
    #[inline]
    pub const fn left(&self) -> LogicalLength {
        LogicalLength::new(self.left as crate::Coord)
    }
    /// Converts the right edge to logical pixels.
    #[inline]
    pub const fn right(&self) -> LogicalLength {
        LogicalLength::new(self.right as crate::Coord)
    }
}

/// Four distances from the edges of a rectangle represented in the coordinate space of physical pixels.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PhysicalEdges {
    /// The top edge in physical pixels.
    pub top: i32,
    /// The bottom edge in physical pixels.
    pub bottom: i32,
    /// The left edge in physical pixels.
    pub left: i32,
    /// The right edge in physical pixels.
    pub right: i32,
}

impl PhysicalEdges {
    /// Construct a new physical edges struct from the given border values, that are assumed to be
    /// in the physical coordinate space.
    pub const fn new(top: i32, bottom: i32, left: i32, right: i32) -> Self {
        Self { top, bottom, left, right }
    }

    /// Convert a given logical edges to a physical edges by dividing the lengths by the
    /// specified scale factor.
    #[inline]
    pub const fn to_logical(&self, scale_factor: f32) -> LogicalEdges {
        LogicalEdges::new(
            self.top_to_logical(scale_factor).0 as f32,
            self.bottom_to_logical(scale_factor).0 as f32,
            self.left_to_logical(scale_factor).0 as f32,
            self.right_to_logical(scale_factor).0 as f32,
        )
    }

    /// Convert the top logical edge to a physical edge by dividing the length by the
    /// specified scale factor.
    #[inline]
    pub const fn top_to_logical(&self, scale_factor: f32) -> LogicalLength {
        LogicalLength::new((self.top as f32 / scale_factor) as crate::Coord)
    }

    /// Convert the bottom logical edge to a physical edge by dividing the length by the
    /// specified scale factor.
    #[inline]
    pub const fn bottom_to_logical(&self, scale_factor: f32) -> LogicalLength {
        LogicalLength::new((self.bottom as f32 / scale_factor) as crate::Coord)
    }

    #[inline]
    /// Convert the left logical edge to a physical edge by dividing the length by the
    /// specified scale factor.
    pub const fn left_to_logical(&self, scale_factor: f32) -> LogicalLength {
        LogicalLength::new((self.left as f32 / scale_factor) as crate::Coord)
    }

    /// Convert the right logical edge to a physical edge by dividing the length by the
    /// specified scale factor.
    #[inline]
    pub const fn right_to_logical(&self, scale_factor: f32) -> LogicalLength {
        LogicalLength::new((self.right as f32 / scale_factor) as crate::Coord)
    }
}
