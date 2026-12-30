//! Ground: line of sight, cover and paths around obstacles. A destroyed wall has radius zero.
use crate::api::{Obstacle, Terrain};
use crate::types::{Pos, UnitKind};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const CELL: f32 = 2.0;
/// Gap kept between a path and an obstacle.
const MARGIN: f32 = 0.2;

/// What has to fit between obstacles.
#[derive(Clone, Copy)]
pub struct Hull {
    pub radius: f32,
    /// Walkers step over low obstacles.
    pub strides: bool,
}

impl Hull {
    pub fn of(kind: UnitKind, radius: f32) -> Self {
        Self { radius, strides: kind == UnitKind::Walker }
    }
    fn blocked_by(self, o: &Obstacle) -> bool {
        o.radius > 0.0 && (o.tall || !self.strides)
    }
}

/// Distance from `p` to the segment `a..b`.
fn segment_distance(a: Pos, b: Pos, p: Pos) -> f32 {
    let d = b - a;
    let len2 = d.x * d.x + d.y * d.y;
    let t = if len2 > 1e-9 { (((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t).distance(p)
}

/// Whether the straight line between two points clears every tall obstacle.
pub fn can_see(terrain: &Terrain, a: Pos, b: Pos) -> bool {
    terrain.obstacles.iter().all(|o| !o.tall || segment_distance(a, b, o.pos) >= o.radius)
}

/// Whether a low obstacle near `target`, or one of the `extra` ones, lies between it and `from`.
pub fn has_cover(terrain: &Terrain, extra: &[Obstacle], from: Pos, target: Pos, reach: f32) -> bool {
    terrain.obstacles
        .iter()
        .chain(extra)
        .any(|o| {
        !o.tall && o.radius > 0.0
            && o.pos.distance(target) - o.radius <= reach
            && o.pos.distance(from) > o.radius + 1.0
            && o.pos.distance(from) > o.pos.distance(target)
            && segment_distance(from, target, o.pos) < o.radius + 0.3
    })
}

/// First obstacle that stops a body moving straight from `a` to `b`. One it already touches
/// counts only if the move goes further in.
pub fn first_block(terrain: &Terrain, a: Pos, b: Pos, hull: Hull) -> Option<&Obstacle> {
    terrain
        .obstacles
        .iter()
        .filter(|o| hull.blocked_by(o))
        .filter(|o| segment_distance(a, b, o.pos) < (o.radius + hull.radius).min(o.pos.distance(a)) - 1e-2)
        .min_by(|p, q| (p.pos.distance(a) - p.radius).total_cmp(&(q.pos.distance(a) - q.radius)))
}

/// Moves `p` inside the field and out of every obstacle it overlaps.
pub fn push_out(terrain: &Terrain, mut p: Pos, hull: Hull) -> Pos {
    let limit = terrain.half_size;
    for _ in 0..3 {
        let mut moved = false;
        for o in terrain.obstacles.iter().filter(|o| hull.blocked_by(o)) {
            let away = p - o.pos;
            let gap = o.radius + hull.radius;
            if away.length() < gap - 1e-3 {
                let dir = if away.length() > 1e-4 { away.normalized() } else { Pos::new(1.0, 0.0) };
                p = o.pos + dir * gap;
                moved = true;
            }
        }
        let (mx, my) = ((limit.x - hull.radius).max(0.0), (limit.y - hull.radius).max(0.0));
        p = Pos::new(p.x.clamp(-mx, mx), p.y.clamp(-my, my));
        if !moved {
            break;
        }
    }
    p
}

/// Grid of free cells for one hull size.
pub struct Nav {
    hull: Hull,
    width: usize,
    height: usize,
    origin: Pos,
    blocked: Vec<bool>,
}

impl Nav {
    pub fn new(terrain: &Terrain, hull: Hull) -> Self {
        let width = ((terrain.half_size.x * 2.0 / CELL).ceil() as usize).max(1);
        let height = ((terrain.half_size.y * 2.0 / CELL).ceil() as usize).max(1);
        let mut nav = Self { hull, width, height, origin: terrain.half_size * -1.0, blocked: Vec::new() };
        nav.blocked = (0..width * height)
            .map(|c| {
                let p = nav.centre(c);
                p.x.abs() + hull.radius > terrain.half_size.x
                    || p.y.abs() + hull.radius > terrain.half_size.y
                    || terrain
                        .obstacles
                        .iter()
                        .any(|o| hull.blocked_by(o) && o.pos.distance(p) < o.radius + hull.radius + MARGIN)
            })
            .collect();
        nav
    }

    pub fn rebuild(&mut self, terrain: &Terrain) {
        *self = Self::new(terrain, self.hull);
    }

    fn centre(&self, c: usize) -> Pos {
        self.origin + Pos::new((c % self.width) as f32 + 0.5, (c / self.width) as f32 + 0.5) * CELL
    }

    fn cell(&self, p: Pos) -> usize {
        let q = (p - self.origin) * (1.0 / CELL);
        let x = (q.x.max(0.0) as usize).min(self.width - 1);
        let y = (q.y.max(0.0) as usize).min(self.height - 1);
        y * self.width + x
    }

    fn octile(&self, a: usize, b: usize) -> u32 {
        let dx = (a % self.width).abs_diff(b % self.width) as u32;
        let dy = (a / self.width).abs_diff(b / self.width) as u32;
        10 * dx.max(dy) + 4 * dx.min(dy)
    }

    /// Waypoints from `from` to `to`, next one last. An unreachable goal gives a path to
    /// the closest reachable cell.
    pub fn path(&self, terrain: &Terrain, from: Pos, to: Pos) -> Vec<Pos> {
        let to = push_out(terrain, to, self.hull);
        if first_block(terrain, from, to, self.hull).is_none() {
            return vec![to];
        }
        // Tight corners can lie wholly in blocked cells: step out to open ground first.
        let entry = self.open_cell(terrain, from);
        let (start, goal) = (entry.unwrap_or_else(|| self.cell(from)), self.cell(to));
        let mut cost = vec![u32::MAX; self.blocked.len()];
        let mut parent = vec![usize::MAX; self.blocked.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        open.push(Reverse((self.octile(start, goal), start)));
        let mut best = (self.octile(start, goal), start);
        while let Some(Reverse((f, c))) = open.pop() {
            let left = self.octile(c, goal);
            if f > cost[c] + left {
                continue;
            }
            best = best.min((left, c));
            if c == goal {
                break;
            }
            let (x, y) = ((c % self.width) as i32, (c / self.width) as i32);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= self.width as i32 || ny >= self.height as i32 {
                    continue;
                }
                let n = ny as usize * self.width + nx as usize;
                let next = cost[c] + if dx != 0 && dy != 0 { 14 } else { 10 };
                if (self.blocked[n] && n != goal) || next >= cost[n] {
                    continue;
                }
                cost[n] = next;
                parent[n] = c;
                open.push(Reverse((next + self.octile(n, goal), n)));
            }
        }
        let mut cells = Vec::new();
        let mut c = best.1;
        while c != start && c != usize::MAX {
            cells.push(self.centre(c));
            c = parent[c];
        }
        if best.1 == goal && !cells.is_empty() {
            cells[0] = to;
        }
        // Keep only the corners: from each point, jump to the furthest one in plain reach.
        let mut path = Vec::new();
        cells.extend(entry.map(|c| self.centre(c)));
        let mut at = from;
        let mut end = cells.len();
        while end > 0 {
            let next = (0..end).find(|&i| first_block(terrain, at, cells[i], self.hull).is_none()).unwrap_or(end - 1);
            at = cells[next];
            path.push(at);
            end = next;
        }
        path.reverse();
        path
    }

    /// The nearest free cell in plain reach, if `from` is not in a free cell itself.
    fn open_cell(&self, terrain: &Terrain, from: Pos) -> Option<usize> {
        if !self.blocked[self.cell(from)] {
            return None;
        }
        (0..self.blocked.len())
            .filter(|&c| !self.blocked[c])
            .map(|c| (self.centre(c).distance(from), c))
            .filter(|&(d, c)| d < 10.0 && first_block(terrain, from, self.centre(c), self.hull).is_none())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, c)| c)
    }
}
