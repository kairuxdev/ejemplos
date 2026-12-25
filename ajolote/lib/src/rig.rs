//! The joints of the axolotl and how they move.

use std::f32::consts::{PI, TAU};

use kairux::{Affine3D, Joint, Quat, SceneError, SpatialSkeleton, Vec3, VertexJoints};

use super::sculpt::{limb, unit, v};
use super::skin::smooth;

pub const JUMP_SECONDS: f32 = 1.4;
pub const JUMP_HEIGHT: f32 = 0.5;
pub const WAVE_SECONDS: f32 = 2.6;

const HIPS: u16 = 0;
const RIBS: u16 = 1;
const CHEST: u16 = 2;
pub const NECK: u16 = 3;
pub const HEAD: u16 = 4;
const TAIL: u16 = 5;
const TAIL_JOINTS: u16 = 14;
/// Three joints for each leg: hip, knee and ankle.
const LEGS: u16 = TAIL + TAIL_JOINTS;

/// Length of the tail along z, from its first joint to its tip.
const TAIL_START: f32 = -1.15;
pub const TAIL_END: f32 = -4.1;

/// Joints of a leg of the +x side; the other one mirrors it.
pub struct Leg {
    pub joints: [Vec3; 3],
    pub radius: [f32; 3],
    /// Where the toes point, in radians to the outside.
    pub outside: f32,
}

pub const FRONT: Leg = Leg {
    joints: [v(0.32, 0.74, 0.36), v(0.62, 0.5, 0.42), v(0.68, 0.17, 0.6)],
    radius: [0.21, 0.165, 0.12],
    outside: 0.35,
};
pub const HIND: Leg = Leg {
    joints: [
        v(0.26, 0.42, -0.98),
        v(0.72, 0.46, -0.72),
        v(0.74, 0.16, -0.98),
    ],
    radius: [0.26, 0.215, 0.125],
    outside: 0.75,
};

impl Leg {
    /// How far a point is, and its place along the leg: 1 at the
    /// knee and 2 at the ankle.
    fn along(&self, p: Vec3) -> (f32, f32) {
        let [hip, knee, ankle] = self.joints;
        let part = |a: Vec3, b: Vec3| {
            let along = b - a;
            ((p - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
        };
        let upper = limb(p, hip, knee, (self.radius[0], self.radius[1]));
        let lower = limb(p, knee, ankle, (self.radius[1], self.radius[2]));
        let foot = p.distance_to(v(ankle.x, 0.08, ankle.z)) - 0.3;
        if p.y < 0.16 && foot < 0.1 {
            (foot.min(lower), 2.0)
        } else if upper < lower {
            (upper, part(hip, knee))
        } else {
            (lower, 1.0 + part(knee, ankle))
        }
    }
}

pub struct Rig {
    body: SpatialSkeleton,
    gill: SpatialSkeleton,
}

/// What the axolotl is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// Seconds since the start.
    pub time: f32,
    /// Seconds since it began to jump and to wave a hand.
    pub jump: Option<f32>,
    pub wave: Option<f32>,
}

fn tail_joint(i: u16) -> f32 {
    TAIL_START + (TAIL_END - TAIL_START) * f32::from(i) / f32::from(TAIL_JOINTS)
}

impl Rig {
    /// `gill` is the middle line of a gill.
    pub fn new(gill: &[Vec3]) -> Result<Self, SceneError> {
        let mut joints = vec![
            (None, v(0.0, 0.42, -0.9)),
            (Some(HIPS), v(0.0, 0.45, -0.25)),
            (Some(HIPS), v(0.0, 0.6, 0.1)),
            (Some(CHEST), v(0.0, 0.85, 0.42)),
            (Some(NECK), v(0.0, 1.1, 0.52)),
        ];
        for i in 0..TAIL_JOINTS {
            let parent = if i == 0 { HIPS } else { TAIL + i - 1 };
            joints.push((Some(parent), v(0.0, 0.42, tail_joint(i))));
        }
        for (leg, side, trunk) in legs() {
            for (i, at) in leg.joints.into_iter().enumerate() {
                let parent = if i == 0 {
                    trunk
                } else {
                    joints.len() as u16 - 1
                };
                joints.push((Some(parent), v(at.x * side, at.y, at.z)));
            }
        }
        let gill = gill
            .iter()
            .zip(0u16..)
            .map(|(at, i)| (i.checked_sub(1), *at));
        Ok(Self {
            body: skeleton(&joints)?,
            gill: skeleton(&gill.collect::<Vec<_>>())?,
        })
    }

    pub fn body(&self, moment: Moment) -> Vec<Affine3D> {
        let time = moment.time;
        let (lift, _) = moment.jump.map_or((0.0, 0.0), jump);
        let air = lift / JUMP_HEIGHT;
        let (raised, shake) = moment.wave.map_or((0.0, 0.0), wave);
        self.body.pose(|joint, rest| {
            let sway = |speed: f32, late: f32| (time * speed - late).sin();
            let joint = joint as u16;
            let turn = match joint {
                RIBS => {
                    let breath = 1.0 + 0.025 * sway(2.1, 0.0);
                    Affine3D::from_scale(v(breath, breath, 1.0))
                }
                NECK => turn(Vec3::UNIT_Y, 0.05 * sway(0.55, 0.0)),
                HEAD => turn(Vec3::UNIT_Y, 0.1 * sway(0.55, 0.4))
                    .compose(turn(Vec3::UNIT_Z, 0.05 * sway(0.83, 0.0) + 0.13 * raised))
                    .compose(turn(Vec3::UNIT_X, 0.035 * sway(1.05, 0.0) - 0.16 * air)),
                TAIL..LEGS => {
                    let along = f32::from(joint - TAIL) / f32::from(TAIL_JOINTS - 1);
                    // Curls to a side and back, as it rises.
                    let rest = 0.17 * (1.0 - 1.75 * along);
                    let swing = (0.03 + 0.1 * along) * sway(1.6, along * 4.2);
                    let rise = 0.075 * smooth(0.1, 0.5, along) * (1.0 - 0.9 * along);
                    turn(Vec3::UNIT_Y, rest + swing).compose(turn(
                        Vec3::UNIT_X,
                        rise + 0.035 * air + 0.012 * sway(1.1, along),
                    ))
                }
                LEGS.. => {
                    let (leg, part) = ((joint - LEGS) / 3, (joint - LEGS) % 3);
                    let side = if leg % 2 == 0 { 1.0 } else { -1.0 };
                    let front = leg < 2;
                    let hangs = match (front, part) {
                        (true, 0) => 0.5,
                        (true, _) => 0.25,
                        (false, 0) => 0.75,
                        (false, _) => 0.35,
                    };
                    let hang = turn(Vec3::UNIT_X, air * hangs);
                    // The hand that waves is the right one.
                    if leg == 1 {
                        let up = match part {
                            0 => raised * 1.0,
                            1 => raised * (0.85 + 0.35 * shake),
                            _ => raised * (0.1 + 0.3 * shake),
                        };
                        hang.compose(turn(Vec3::UNIT_Z, side * up))
                    } else {
                        hang
                    }
                }
                _ => Affine3D::IDENTITY,
            };
            rest.compose(turn)
        })
    }

    /// A gill that bends more towards its tip. `late` sets it
    /// apart from the others.
    pub fn gill(&self, moment: Moment, late: f32) -> Vec<Affine3D> {
        let (lift, _) = moment.jump.map_or((0.0, 0.0), jump);
        self.gill.pose(|joint, rest| {
            let far = joint as f32 * 0.55;
            let up = 0.055 * (moment.time * 1.7 - late - far).sin() + 0.09 * lift;
            let aside = 0.05 * (moment.time * 1.25 - late * 1.4 - far).sin();
            rest.compose(turn(Vec3::UNIT_Z, up))
                .compose(turn(Vec3::UNIT_Y, aside))
        })
    }

    /// The joints that a point of the body follows. `torso` is how
    /// far it is from the trunk.
    pub fn follow_body(&self, p: Vec3, torso: f32) -> VertexJoints {
        let mut found = spine(p);
        for (i, (leg, side, _)) in legs().into_iter().enumerate() {
            let (distance, along) = leg.along(v(p.x * side, p.y, p.z));
            let share = smooth(-0.14, 0.14, torso - distance);
            if share <= 0.0 || p.x * side < 0.0 {
                continue;
            }
            for (_, weight) in &mut found {
                *weight *= 1.0 - share;
            }
            let knee = smooth(0.7, 1.3, along);
            let ankle = smooth(1.6, 2.0, along);
            let first = LEGS + 3 * i as u16;
            found.extend([
                (first, share * (1.0 - knee)),
                (first + 1, share * knee * (1.0 - ankle)),
                (first + 2, share * ankle),
            ]);
        }
        VertexJoints::strongest(found).unwrap_or(VertexJoints::one(HIPS))
    }

    /// For what lies along the back and the tail.
    pub fn follow_spine(&self, p: Vec3) -> VertexJoints {
        VertexJoints::strongest(spine(p)).unwrap_or(VertexJoints::one(HIPS))
    }

    /// `part` goes from 0 at the head to 1 at the tip.
    pub fn follow_gill(&self, part: f32) -> VertexJoints {
        let last = self.gill.joints().len() - 1;
        let at = (part * last as f32 - 0.5).clamp(0.0, last as f32);
        let first = (at as usize).min(last - 1) as u16;
        let weight = at - f32::from(first);
        VertexJoints::strongest([(first, 1.0 - weight), (first + 1, weight)])
            .unwrap_or(VertexJoints::one(0))
    }
}

fn legs() -> [(Leg, f32, u16); 4] {
    [
        (FRONT, 1.0, CHEST),
        (FRONT, -1.0, CHEST),
        (HIND, 1.0, HIPS),
        (HIND, -1.0, HIPS),
    ]
}

/// Joints with their parents and places in the mesh.
fn skeleton(joints: &[(Option<u16>, Vec3)]) -> Result<SpatialSkeleton, SceneError> {
    let from = |parent: u16| joints[usize::from(parent)].1;
    let made = joints.iter().map(|(parent, at)| Joint {
        parent: *parent,
        rest: Affine3D::from_translation(*at - parent.map_or(Vec3::ZERO, from)),
    });
    SpatialSkeleton::new(made.collect())
}

/// Weights along the back. Each joint is strongest halfway to the
/// next one.
fn spine(p: Vec3) -> Vec<(u16, f32)> {
    let mut found = Vec::with_capacity(10);
    let trunk = smooth(-0.85, -0.05, p.z);
    let first = TAIL_START - 0.1;
    if p.z > first {
        let hips = smooth(first, -0.95, p.z);
        let ribs = 0.8 * smooth(-0.95, -0.5, p.z) * smooth(0.35, 0.0, p.z);
        let neck = smooth(0.72, 1.0, p.y) * smooth(0.2, 0.45, p.z);
        let rest = hips * (1.0 - ribs) * (1.0 - neck);
        found.extend([
            (TAIL, 1.0 - hips),
            (RIBS, hips * ribs),
            (NECK, hips * (1.0 - ribs) * neck),
            (HIPS, rest * (1.0 - trunk)),
            (CHEST, rest * trunk),
        ]);
    } else {
        let step = (TAIL_END - TAIL_START) / f32::from(TAIL_JOINTS);
        let at = ((p.z - first) / step).clamp(0.0, f32::from(TAIL_JOINTS - 1));
        let joint = (at as u16).min(TAIL_JOINTS - 2);
        let part = at - f32::from(joint);
        found.extend([(TAIL + joint, 1.0 - part), (TAIL + joint + 1, part)]);
    }
    found
}

/// Height of a jump and how much the body is squashed, `time`
/// seconds after it starts.
pub fn jump(time: f32) -> (f32, f32) {
    let t = (time / JUMP_SECONDS).clamp(0.0, 1.0);
    // Crouches, flies and lands.
    let lift = JUMP_HEIGHT * (PI * ((t - 0.15) / 0.6).clamp(0.0, 1.0)).sin();
    let crouch = 0.12 * (PI * (t / 0.15).clamp(0.0, 1.0)).sin();
    let land = 0.14 * (PI * ((t - 0.75) / 0.25).clamp(0.0, 1.0)).sin();
    (lift, crouch + land)
}

/// How high the hand is, from 0 to 1, and its swing.
fn wave(time: f32) -> (f32, f32) {
    let t = (time / WAVE_SECONDS).clamp(0.0, 1.0);
    let raised = smooth(0.0, 0.22, t) * smooth(1.0, 0.78, t);
    (raised, (t * 4.0 * TAU).sin() * raised)
}

pub fn turn(axis: Vec3, angle: f32) -> Affine3D {
    Affine3D::from_rotation_quat(Quat::from_axis_angle(unit(axis), angle).unwrap_or(Quat::IDENTITY))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> Rig {
        Rig::new(&[v(0.0, 0.0, 0.0), v(0.5, 0.0, 0.0), v(1.0, 0.0, 0.0)]).unwrap()
    }

    #[test]
    fn a_jump_and_a_wave_start_and_end_at_rest() {
        for time in [0.0, JUMP_SECONDS] {
            let (lift, squash) = jump(time);
            assert!(lift.abs() < 1e-3 && squash.abs() < 1e-3);
        }
        assert!(jump(JUMP_SECONDS * 0.45).0 > 0.99 * JUMP_HEIGHT);
        for time in [0.0, WAVE_SECONDS] {
            assert!(wave(time).0 < 1e-3);
        }
        assert!(wave(WAVE_SECONDS / 2.0).0 > 0.99);
    }

    #[test]
    fn feet_stay_on_the_ground_while_it_breathes() {
        let rig = rig();
        for step in 0..60 {
            let time = step as f32 * 0.37;
            let moment = Moment {
                time,
                ..Moment::default()
            };
            let pose = rig.body(moment);
            for (leg, side, _) in legs() {
                let [_, _, ankle] = leg.joints;
                let sole = v(ankle.x * side, 0.0, ankle.z + 0.1);
                let joints = rig.follow_body(sole, 0.6);
                let moved = joints.joints.iter().zip(joints.weights);
                let moved = moved.fold(Vec3::ZERO, |sum, (joint, weight)| {
                    sum + pose[usize::from(*joint)].apply_point(sole) * weight
                });
                assert!(moved.distance_to(sole) < 1e-4);
            }
        }
    }

    #[test]
    fn the_hand_that_waves_goes_up() {
        let rig = rig();
        let moment = Moment {
            wave: Some(WAVE_SECONDS / 2.0),
            ..Moment::default()
        };
        let pose = rig.body(moment);
        let [_, _, hand] = FRONT.joints;
        let height = |joint: u16, side: f32| {
            let at = pose[usize::from(joint)].apply_point(v(hand.x * side, hand.y, hand.z));
            at.y
        };
        assert!(height(LEGS + 5, -1.0) > 0.9);
        assert!((height(LEGS + 2, 1.0) - hand.y).abs() < 1e-3);
    }
}
