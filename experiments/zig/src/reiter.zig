//! Reiter snow-crystal CA, a line-for-line port of pieces/snowflake (Rust), exposed
//! through a C ABI so Rust can link it as a static library.
const std = @import("std");

pub const R: i32 = 80;
const S: i32 = 2 * R + 3;
const N: usize = @intCast(S * S);
const NB = [6]isize{ S, -S, 1, -1, S - 1, -(S - 1) };

const Cell = struct { idx: u32, dist: u8 };

pub const Crystal = extern struct {
    alpha: f32,
    beta: f32,
    gamma: f32,
    steps: u32,
    radius: i32,
    s: [*]f32,
    u: [*]f32,
    next: [*]f32,
    frozen_at: [*]u32,
    receptive: [*]bool,
    order: [*]Cell,
    order_len: usize,
};

const alloc = std.heap.page_allocator;

fn idx(q: i32, r: i32) usize {
    return @intCast((q + R + 1) * S + (r + R + 1));
}

fn inside(q: i32, r: i32) bool {
    return @abs(q) <= R and @abs(r) <= R and @abs(q + r) <= R;
}

fn hexDist(q: i32, r: i32) i32 {
    return @intCast((@abs(q) + @abs(r) + @abs(q + r)) / 2);
}

fn lessThan(_: void, a: Cell, b: Cell) bool {
    return if (a.dist != b.dist) a.dist < b.dist else a.idx < b.idx;
}

fn mark(c: *Crystal, i: usize) void {
    c.receptive[i] = true;
    for (NB) |o| c.receptive[@intCast(@as(isize, @intCast(i)) + o)] = true;
}

export fn xz_new(alpha: f32, beta: f32, gamma: f32) ?*Crystal {
    const c = alloc.create(Crystal) catch return null;
    const s = alloc.alloc(f32, N) catch return null;
    const u = alloc.alloc(f32, N) catch return null;
    const next = alloc.alloc(f32, N) catch return null;
    const fz = alloc.alloc(u32, N) catch return null;
    const rc = alloc.alloc(bool, N) catch return null;
    @memset(s, beta);
    @memset(u, beta);
    @memset(next, 0);
    @memset(fz, std.math.maxInt(u32));
    @memset(rc, false);
    var order: std.ArrayList(Cell) = .empty;
    var q: i32 = -R;
    while (q <= R) : (q += 1) {
        var r: i32 = -R;
        while (r <= R) : (r += 1) {
            if (inside(q, r)) order.append(alloc, .{ .idx = @intCast(idx(q, r)), .dist = @intCast(hexDist(q, r)) }) catch return null;
        }
    }
    std.mem.sort(Cell, order.items, {}, lessThan);
    c.* = .{
        .alpha = alpha,
        .beta = beta,
        .gamma = gamma,
        .steps = 0,
        .radius = 0,
        .s = s.ptr,
        .u = u.ptr,
        .next = next.ptr,
        .frozen_at = fz.ptr,
        .receptive = rc.ptr,
        .order = order.items.ptr,
        .order_len = order.items.len,
    };
    c.s[idx(0, 0)] = 1.0;
    c.frozen_at[idx(0, 0)] = 0;
    mark(c, idx(0, 0));
    return c;
}

fn step(c: *Crystal) void {
    const lim: u8 = @intCast(@min(c.radius + 24, R));
    const order = c.order[0..c.order_len];
    var active: usize = 0;
    while (active < order.len and order[active].dist <= lim) active += 1;
    for (order[0..active]) |cell| {
        const i: usize = cell.idx;
        if (c.receptive[i]) {
            c.u[i] = 0.0;
            c.next[i] = c.s[i] + c.gamma;
        } else {
            c.u[i] = c.s[i];
            c.next[i] = 0.0;
        }
    }
    for (order[0..active]) |cell| {
        const i: usize = cell.idx;
        if (@as(i32, cell.dist) == R) {
            c.next[i] = c.beta;
            continue;
        }
        var sum: f32 = 0.0;
        for (NB) |o| sum += c.u[@intCast(@as(isize, @intCast(i)) + o)];
        const ui = c.u[i];
        c.next[i] += ui + c.alpha * 0.5 * (sum / 6.0 - ui);
    }
    c.steps += 1;
    for (order[0..active]) |cell| {
        const i: usize = cell.idx;
        const v = c.next[i];
        if (v >= 1.0 and c.frozen_at[i] == std.math.maxInt(u32)) {
            c.frozen_at[i] = c.steps;
            c.radius = @max(c.radius, @as(i32, cell.dist));
            mark(c, i);
        }
        c.s[i] = v;
    }
    const end = @min(active + 6 * (@as(usize, lim) + 1), order.len);
    for (order[active..end]) |cell| c.u[cell.idx] = c.beta;
}

export fn xz_step(c: *Crystal, n: u32) void {
    var k: u32 = 0;
    while (k < n) : (k += 1) step(c);
}

export fn xz_radius(c: *const Crystal) i32 {
    return c.radius;
}

export fn xz_steps(c: *const Crystal) u32 {
    return c.steps;
}

export fn xz_frozen_at(c: *const Crystal, q: i32, r: i32) u32 {
    if (!inside(q, r)) return std.math.maxInt(u32);
    return c.frozen_at[idx(q, r)];
}

export fn xz_free(c: *Crystal) void {
    alloc.free(c.s[0..N]);
    alloc.free(c.u[0..N]);
    alloc.free(c.next[0..N]);
    alloc.free(c.frozen_at[0..N]);
    alloc.free(c.receptive[0..N]);
    alloc.free(c.order[0..c.order_len]);
    alloc.destroy(c);
}

test "grows with six-fold symmetry" {
    const c = xz_new(1.0, 0.4, 0.001).?;
    defer xz_free(c);
    xz_step(c, 400);
    try std.testing.expect(xz_radius(c) > 3);
    var q: i32 = -R;
    while (q <= R) : (q += 1) {
        var r: i32 = -R;
        while (r <= R) : (r += 1) {
            const a = xz_frozen_at(c, q, r) != std.math.maxInt(u32);
            const b = xz_frozen_at(c, -r, q + r) != std.math.maxInt(u32);
            try std.testing.expectEqual(a, b);
        }
    }
}
