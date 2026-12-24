# Dovecot from Alpine rather than the upstream image: that one publishes amd64 only, and half the
# development machines here are arm64, where it dies under emulation.
#
# LMTP is a package of its own on Alpine, and it is what the submission container delivers into.
#
# Alpine's image by its digest, the index that names it for both processors, so a tag moved under it
# changes nothing here. `docker buildx imagetools inspect alpine:3.20` prints the digest of a newer
# one, which comes in by hand once it has been public for seven days, in both files at once.
FROM alpine:3.20@sha256:d9e853e87e55526f6b2917df91a2115c36dd7c696a35be12163d44e6e2a4b6bc

RUN apk add --no-cache dovecot=2.3.21.1-r0 dovecot-lmtpd=2.3.21.1-r0 \
    && adduser -D -u 1000 -h /srv/mail mailuser \
    && mkdir -p /srv/mail \
    && chown mailuser:mailuser /srv/mail

COPY config/dovecot.conf /etc/dovecot/dovecot.conf

# 143 is published to this machine's loopback; 24 and 12345 stay on the network compose makes.
EXPOSE 143 24 12345
CMD ["dovecot", "-F"]
