%define	debug %nil
%define debug_package %nil
%define	rustver 1.95.0

%global proxy $(echo ${PROXY:-0})
%define optproxy %{?proxy:--proxy %{proxy}}

Name:		rabf
Version:	0.6.3
Release:	1
Summary:	ABF console client rewritten in Rust
URL:		https://r11.org.ru
Source0:	%{name}-%{version}.tar.gz
License:	GPLv3
Group:		Development/Other
BuildRequires:	curl
BuildRequires:	cmake
BuildRequires:	git-core
BuildRequires:	upx
BuildRequires:	mold
BuildRequires:	rustup
%if %{mdvver} > 201610
BuildRequires:  rust >= %{rustver}
BuildRequires:  cargo
%endif


%description
rabf is a Rust rewrite of the Python abf-console-client for ABF

%prep
%setup -q
%if %{mdvver} <= 201610
rustup-init -y --profile default --default-toolchain %{rustver}
%endif

%build
%if %{mdvver} <= 201610
source "$HOME/.cargo/env"
%endif

cargo build --release


%install
install -Dm0755 target/release/%{name} %{buildroot}%{_bindir}/%{name}


%files
%doc README.md LICENSE*
%{_bindir}/%{name}

%check
%if %{mdvver} <= 201610
source "$HOME/.cargo/env"
%endif
cargo test --release --locked || true
