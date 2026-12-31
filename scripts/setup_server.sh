#!/usr/bin/env bash
# One-time setup of a fresh Ubuntu 24.04 or later (sudo-rs from 25.10) server for Derbe. Safe to run again.
#
# Using the public half of the GitHub Actions deploy key:
#   scp scripts/setup_server.sh root@SERVER_IP:/root/
#   ssh root@SERVER_IP 'DEPLOY_PUBLIC_KEY="$(cat)" bash /root/setup_server.sh' < derbe_deploy.pub
#
# Installs Docker, nginx and certbot, creates the `deploy` user the Deploy workflow logs in
# as, points nginx at the config the workflow switches, opens only SSH and the web ports,
# turns off SSH password logins, turns on security updates and schedules the nightly
# database backup. Then point DNS at the server and run the Deploy workflow.
set -euo pipefail

DEPLOY_USER="deploy"
DEPLOY_DIR="/home/$DEPLOY_USER/derbe"
ACTIVE_CONF="$DEPLOY_DIR/nginx.active.conf"

[[ $EUID -eq 0 ]] || { echo "Run this as root." >&2; exit 1; }
: "${DEPLOY_PUBLIC_KEY:?Set DEPLOY_PUBLIC_KEY to the public half of the deploy SSH key}"
ssh-keygen -lf <(printf '%s\n' "$DEPLOY_PUBLIC_KEY") >/dev/null 2>&1 ||
    { echo "DEPLOY_PUBLIC_KEY is not an SSH public key." >&2; exit 1; }
    
: "${DERBE_DOMAIN:?Set DERBE_DOMAIN, e.g. derbe.app}"
: "${LETSENCRYPT_EMAIL:?Set LETSENCRYPT_EMAIL, the email certbot registers with}"
# Both go into the sudo rules, so allow only plain characters.
[[ $DERBE_DOMAIN =~ ^[a-z0-9.-]+$ ]] || { echo "DERBE_DOMAIN looks wrong." >&2; exit 1; }
[[ $LETSENCRYPT_EMAIL =~ ^[A-Za-z0-9._+-]+@[A-Za-z0-9.-]+$ ]] ||
    { echo "LETSENCRYPT_EMAIL looks wrong." >&2; exit 1; }

step() { printf '\n== %s\n' "$1"; }

step "Packages"
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get upgrade -y
apt-get install -y ca-certificates curl cron nginx certbot python3-certbot-nginx ufw \
    unattended-upgrades
# Install security updates automatically every day.
cat > /etc/apt/apt.conf.d/20auto-upgrades <<'APT'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
APT

step "Docker"
# Docker's own script installs the engine and the compose plugin.
docker compose version >/dev/null 2>&1 || curl -fsSL https://get.docker.com | sh
systemctl enable --now docker

step "Deploy user"
id "$DEPLOY_USER" >/dev/null 2>&1 || useradd --create-home --shell /bin/bash "$DEPLOY_USER"
# The workflow runs docker compose. Membership of the docker group amounts to root on this
# server, so the deploy key is what really protects it.
usermod -aG docker "$DEPLOY_USER"
install -d -m 700 -o "$DEPLOY_USER" -g "$DEPLOY_USER" "/home/$DEPLOY_USER/.ssh"
keys="/home/$DEPLOY_USER/.ssh/authorized_keys"
touch "$keys"
# Add the key, keeping any already there.
grep -Fqx -- "$DEPLOY_PUBLIC_KEY" "$keys" || printf '%s\n' "$DEPLOY_PUBLIC_KEY" >> "$keys"
chown "$DEPLOY_USER:$DEPLOY_USER" "$keys"
chmod 600 "$keys"
install -d -m 755 -o "$DEPLOY_USER" -g "$DEPLOY_USER" "$DEPLOY_DIR"

step "Sudo rules for the Deploy workflow"
# sudo-rs (Ubuntu 25.10 and later) doesn't allow wildcards in arguments, so each rule
# is the exact command deploy.yml runs. If the domain or email changes, run this again.
# Switching nginx configs needs no sudo: the workflow repoints nginx.active.conf.
sudoers_tmp="$(mktemp)"
cat > "$sudoers_tmp" <<SUDOERS
$DEPLOY_USER ALL=(root) NOPASSWD: $(command -v nginx) -t, $(command -v systemctl) reload nginx, $(type -P test) -f /etc/letsencrypt/live/$DERBE_DOMAIN/fullchain.pem, $(command -v certbot) certonly --nginx -d $DERBE_DOMAIN -m $LETSENCRYPT_EMAIL --agree-tos --non-interactive
SUDOERS
# Check before installing: a bad file in /etc/sudoers.d can break sudo for everyone.
visudo -cf "$sudoers_tmp"
install -m 440 -o root -g root "$sudoers_tmp" /etc/sudoers.d/derbe-deploy
rm -f "$sudoers_tmp"

step "nginx"
# nginx loads whatever nginx.active.conf points to: the HTTP-only bootstrap config until
# certbot has a certificate, then the HTTPS config. Remove the old file first: an earlier
# workflow made it a symlink, and writing through that would overwrite the real config.
rm -f /etc/nginx/sites-available/derbe
printf 'include %s;\n' "$ACTIVE_CONF" > /etc/nginx/sites-available/derbe
ln -sfn /etc/nginx/sites-available/derbe /etc/nginx/sites-enabled/derbe
rm -f /etc/nginx/sites-enabled/default
# A placeholder so nginx starts before the first deploy. An existing config is left alone.
if [[ ! -e $ACTIVE_CONF && ! -L $ACTIVE_CONF ]]; then
    echo "# Replaced by the Deploy workflow" > "$ACTIVE_CONF"
    chown "$DEPLOY_USER:$DEPLOY_USER" "$ACTIVE_CONF"
fi
nginx -t
systemctl enable nginx
systemctl reload-or-restart nginx
# The certbot package renews certificates with this timer.
systemctl enable --now certbot.timer

step "Firewall"
# SSH first, so turning the firewall on can't cut off this session. The containers publish
# their ports on 127.0.0.1 only, so Docker's own iptables rules expose nothing.
ufw allow OpenSSH
ufw allow "Nginx Full"
ufw --force enable

step "SSH"
# Keys only. This file sorts before Ubuntu's 50-cloud-init.conf, and sshd keeps the first
# value it reads. Skipped if root has no key, so it can't lock you out.
if [[ -s /root/.ssh/authorized_keys ]]; then
    cat > /etc/ssh/sshd_config.d/10-derbe.conf <<'SSHD'
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin prohibit-password
SSHD
    sshd -t
    systemctl try-reload-or-restart ssh
else
    echo "WARNING: root has no SSH key, so password logins are still allowed."
fi

step "Nightly database backup"
# Run through bash, so it works even if the copied script loses its executable bit.
backup="$DEPLOY_DIR/backup-db.sh"
{
    crontab -u "$DEPLOY_USER" -l 2>/dev/null | grep -Fv "$backup" || true
    echo "0 3 * * * bash $backup >> $DEPLOY_DIR/backup.log 2>&1"
} | crontab -u "$DEPLOY_USER" -
systemctl enable --now cron

step "Done"
docker --version
docker compose version
nginx -v
ufw status
[[ ! -f /var/run/reboot-required ]] || echo "A kernel update needs a reboot: run 'reboot'."
cat <<'NEXT'

Next:
  1. Point the domain's DNS A record at this server.
  2. Deploy (./deploy_prod.sh). The first deploy gets the TLS certificate.
  3. Create the first admin (DEPLOYMENT.md, "First admin").
NEXT