# RustyPapers RPM — binary package built from the prebuilt release
# tarball published with each GitHub release (the same tarball that
# carries the per-user install.sh). Build with:
#   packaging/rpm/build-rpm.sh
# or by hand: put the tarball in ~/rpmbuild/SOURCES, then
#   rpmbuild -bb packaging/rpm/rustypapers.spec
#
# Installing never changes the default PDF/Markdown/text handler.

# The payload binary is prebuilt and pre-stripped: no debuginfo
# subpackage, no build-id links, no re-stripping.
%global debug_package %{nil}
%define _build_id_links none
%global __strip /bin/true

Name:           rustypapers
Version:        0.35.1
Release:        1%{?dist}
Summary:        Minimal tabbed PDF, Markdown and text viewer

License:        GPL-2.0-or-later
URL:            https://github.com/UrbishCodes/RustyPapers
Source0:        %{url}/releases/download/v%{version}/rustypapers-%{version}-x86_64.tar.gz

BuildArch:      x86_64

# DT_NEEDED sonames (poppler-glib, glib, gobject, cairo, glibc) are
# picked up automatically by rpmbuild; these Requires cover the
# libraries the app dlopens at runtime (EGL/Wayland/X11 input,
# D-Bus for the file portal, fontconfig).
Requires:       poppler-glib
Requires:       glib2
Requires:       cairo
Requires:       libglvnd-egl
Requires:       wayland
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libX11
Requires:       libXi
Requires:       libXcursor
Requires:       dbus-libs
Requires:       fontconfig

%description
RustyPapers is a fast, native PDF, Markdown and plain-text viewer
for Linux: many documents as tabs in a single window, sharp
Poppler rendering, and search across all open documents at once.

Built with Rust, egui/eframe and Poppler (libpoppler-glib).
Installing this package does not change the default handler for
PDF, Markdown or text files.

%prep
%setup -q -n rustypapers-%{version}-x86_64

%build
# Nothing to compile: Source0 is the prebuilt release tarball.

%install
install -Dm755 rustypapers %{buildroot}%{_bindir}/rustypapers
install -Dm644 rustypapers.desktop \
    %{buildroot}%{_datadir}/applications/rustypapers.desktop
for size in 16 32 48 64 128 256; do
    install -Dm644 "icons/rustypapers-$size.png" \
        "%{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/rustypapers.png"
done
install -Dm644 rustypapers.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rustypapers.svg

%post
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q -f %{_datadir}/icons/hicolor 2>/dev/null || :

%postun
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q -f %{_datadir}/icons/hicolor 2>/dev/null || :

%files
%{_bindir}/rustypapers
%{_datadir}/applications/rustypapers.desktop
%{_datadir}/icons/hicolor/*/apps/rustypapers.png
%{_datadir}/icons/hicolor/scalable/apps/rustypapers.svg

%changelog
* Sat Dec 12 2026 Urbish Ghimire <ghimireurbish@gmail.com> - 0.35.1-1
- First RPM packaging of RustyPapers.
