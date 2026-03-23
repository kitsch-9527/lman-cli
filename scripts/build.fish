#!/usr/bin/env fish

# Build release binaries for Linux and Windows.
# Usage:
#   fish scripts/build.fish
#   fish scripts/build.fish linux
#   fish scripts/build.fish windows

set -l project_root (cd (dirname (status filename))/..; pwd)
set -l crate_name lman-cli
set -l dist_dir "$project_root/dist"

set -l linux_target x86_64-unknown-linux-gnu
set -l windows_target x86_64-pc-windows-gnu

set -l targets
if test (count $argv) -eq 0
    set targets $linux_target $windows_target
else
    for arg in $argv
        switch $arg
            case linux
                set -a targets $linux_target
            case windows win
                set -a targets $windows_target
            case '*'
                echo "Unknown arg: $arg"
                echo "Use: linux | windows"
                exit 1
        end
    end
end

mkdir -p "$dist_dir"

for target in $targets
    echo "==> Ensuring rust target: $target"
    rustup target add $target
    or exit 1

    echo "==> Building release for $target"
    cargo build --release --target $target
    or exit 1

    if string match -q "*windows*" "$target"
        set -l bin_path "$project_root/target/$target/release/$crate_name.exe"
        set -l out_path "$dist_dir/$crate_name-$target.exe"
    else
        set -l bin_path "$project_root/target/$target/release/$crate_name"
        set -l out_path "$dist_dir/$crate_name-$target"
    end

    if not test -f "$bin_path"
        echo "Build output not found: $bin_path"
        exit 1
    end

    cp "$bin_path" "$out_path"
    or exit 1
    echo "==> Output: $out_path"
end

echo "Done. Artifacts are in: $dist_dir"
