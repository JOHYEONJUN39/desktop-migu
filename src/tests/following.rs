//! Between two drawings she keeps her pose, but not her distance from a moving
//! window or hand.
use super::*;

/// Where the middle of her face is on screen.
fn face(p: &Pet) -> Vec2 {
    let points = &p.drawing.points[rig().parts[rig::FACE].vertices.clone()];
    let sum: glam::Vec3 = points.iter().sum();
    p.drawing
        .screen_point((sum / points.len() as f32).truncate())
}

#[test]
fn a_moving_window_carries_the_current_drawing_without_a_jump_at_the_next() {
    let r = rig();
    let mut p = pet();
    let sill = ledge(7, -1.3, 1.1, 0.74);
    p.brain.set_ledges(vec![sill], 1.);
    let grip = grab_tie(&mut p);
    p.moved(r, grip + Vec2::Y * 1.34, 0.2);
    steps(&mut p, 14);
    p.button(r, false, 0.92);
    steps(&mut p, 60);
    let (_, from) = p.brain.seat().expect("on the window");
    let (shown, frame) = (face(&p), p.frame);
    let by = Vec2::new(0.05, 0.02);
    p.brain.set_ledges(
        vec![ledges::Ledge {
            anchor: sill.anchor + by.x,
            left: sill.left + by.x,
            right: sill.right + by.x,
            y: sill.y + by.y,
            ..sill
        }],
        1.,
    );
    let (id, to) = p.brain.seat().unwrap();
    assert_eq!(id, sill.id);
    assert!((to - from).distance(by) < 1e-5);
    p.ride(to - from);
    assert_eq!(p.frame, frame, "the pose waits for its turn");
    assert!((face(&p) - shown).distance(by) < 1e-5);
    p.step(r);
    // Only her own small movements may be left.
    assert!((face(&p) - shown).distance(by) < 0.03, "carried twice");
}

#[test]
fn the_held_point_stays_under_the_hand_between_drawings() {
    let r = rig();
    let mut p = pet();
    let grip = grab_tie(&mut p);
    p.moved(r, grip + Vec2::Y * 0.5, 0.2);
    steps(&mut p, 10);
    assert_eq!(p.brain.act, Hold);
    let hit = p.brain.hold.unwrap();
    let held = |p: &Pet| {
        p.drawing
            .screen_point(hit.position(r, &p.drawing.points).truncate())
    };
    let frame = p.frame;
    for i in 1..=5 {
        let q = grip + Vec2::new(0.04 * i as f32, 0.5);
        p.moved(r, q, 0.75 + i as f32 * 0.005);
        p.stick(r);
        assert!(held(&p).distance(q) < 1e-3, "{:?} {q:?}", held(&p));
    }
    assert_eq!(p.frame, frame);
    assert_eq!(p.stick(r).length(), 0., "nothing left to catch up");
}
