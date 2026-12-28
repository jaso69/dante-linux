# Lo necesario para compilar PatchRed y su .rpm (lo usa scripts/rpm.sh).
ARG VERSION=44
FROM registry.fedoraproject.org/fedora:${VERSION}
RUN dnf -y --setopt=install_weak_deps=False install cargo rust gcc rpm-build python3 desktop-file-utils libappstream-glib \
 && dnf clean all && cargo --version
