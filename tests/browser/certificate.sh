#!/usr/bin/env bash
# Makes a certificate for the stand-in GitHub: ca.pem, cert.pem and key.pem in the given directory.
set -euo pipefail
export MSYS_NO_PATHCONV=1
cd "$1"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=FLC Test" -keyout ca.key -out ca.pem \
	-addext "keyUsage=critical,keyCertSign,cRLSign" 2> /dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=github.com" -keyout key.pem -out request.pem 2> /dev/null
printf '%s\n' "subjectAltName=DNS:github.com,DNS:api.github.com,DNS:objects.githubusercontent.com" \
	"extendedKeyUsage=serverAuth" "basicConstraints=CA:FALSE" > extensions
openssl x509 -req -in request.pem -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 \
	-extfile extensions -out cert.pem 2> /dev/null
rm ca.key
