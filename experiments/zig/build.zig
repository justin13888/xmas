const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const mod = b.createModule(.{
        .root_source_file = b.path("src/reiter.zig"),
        .target = target,
        .optimize = optimize,
        // Rust links position-independent executables by default.
        .pic = true,
    });
    const lib = b.addLibrary(.{
        .name = "xmas_reiter",
        .linkage = .static,
        .root_module = mod,
    });
    // Rust links this archive; no C runtime is needed (page allocator only).
    lib.bundle_compiler_rt = true;
    b.installArtifact(lib);

    const tests = b.addTest(.{ .root_module = mod });
    const run_tests = b.addRunArtifact(tests);
    b.step("test", "Run Zig unit tests").dependOn(&run_tests.step);
}
