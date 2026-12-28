// Derived from GamepadMotionHelpers (MIT), see NOTICE.md
//! Minimal 3-vector helpers (f32), enough for gravity tracking.

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }
    pub fn from_array(a: [f32; 3]) -> Vec3 {
        Vec3::new(a[0], a[1], a[2])
    }
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }
    pub fn scale(self, k: f32) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
    /// Unit vector, or zero for a zero vector.
    pub fn normalized(self) -> Vec3 {
        let l = self.length();
        if l > 0.0 {
            self.scale(1.0 / l)
        } else {
            Vec3::ZERO
        }
    }
    /// Rotate by `angle` radians about `axis` (right-handed, Rodrigues). A zero axis returns self.
    pub fn rotated(self, axis: Vec3, angle: f32) -> Vec3 {
        let k = axis.normalized();
        if k == Vec3::ZERO {
            return self;
        }
        let (s, c) = angle.sin_cos();
        self.scale(c) + k.cross(self).scale(s) + k.scale(k.dot(self) * (1.0 - c))
    }
}

impl std::ops::Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
