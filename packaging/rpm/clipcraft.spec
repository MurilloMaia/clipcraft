# The .rpm for Fedora, openSUSE and RHEL-like systems (#305). It is not built from source:
# scripts/package-rpm.sh unpacks the release's .deb (built by cargo-packager from the settings in
# apps/clipcraft/Cargo.toml) and passes its files here as cc_root, so both packages always hold
# the same programs, desktop entry and icons. The script also passes cc_version, cc_licenses and
# cc_date (the build day, for the changelog entry).

Name:           clipcraft
Version:        %{cc_version}
Release:        1
Summary:        Clipboard manager with history, snippets and secrets
License:        MIT OR Apache-2.0
URL:            https://murillomaia.github.io/clipcraft/
BuildArch:      x86_64

# rpmbuild adds what the programs link against (glibc, libgcc, dbus) by itself. winit and eframe
# open these at run time, so it cannot see them; without them the window does not open. They are
# named by library, not by package, because Fedora and openSUSE call the packages differently.
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXrandr.so.2()(64bit)
Requires:       libXi.so.6()(64bit)
Requires:       libGL.so.1()(64bit)
Requires:       libEGL.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit)
# The system font lookup for Japanese, Chinese and other scripts opens it at run time (#266).
Requires:       libfontconfig.so.1()(64bit)
Requires:       hicolor-icon-theme
# Secrets need a Secret Service (GNOME Keyring, KWallet, KeePassXC). It is not listed: each
# desktop brings its own under a different package name. Without one, Secrets cannot be kept.

# The binaries are already stripped release builds: no debug package, no build-id links and none
# of the distribution's post-install scripts, which would change the files.
%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}

%description
ClipCraft is a private, keyboard-first clipboard manager: a searchable
history of what you copy, snippets with placeholders, and secrets that stay
in the system's Secret Service. Nothing you copy is sent anywhere. The
package also holds clipcraft-cli, the command line for scripts and AI tools.

%prep

%build

%install
cp -a %{cc_root}/. %{buildroot}/
install -Dm644 %{cc_licenses}/LICENSE-MIT %{buildroot}%{_datadir}/licenses/%{name}/LICENSE-MIT
install -Dm644 %{cc_licenses}/LICENSE-APACHE %{buildroot}%{_datadir}/licenses/%{name}/LICENSE-APACHE

%files
%attr(0755, root, root) %{_bindir}/clipcraft
%attr(0755, root, root) %{_bindir}/clipcraft-cli
%{_datadir}/applications/clipcraft.desktop
%{_datadir}/icons/hicolor/*/apps/clipcraft.*
%{_datadir}/licenses/%{name}/

# What changed is in CHANGELOG.md; rpm wants one entry of its own.
%changelog
* %{cc_date} Murillo Maia - %{version}-1
- ClipCraft %{version}: https://github.com/MurilloMaia/clipcraft/blob/main/CHANGELOG.md
