#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""A stream that arrives bit by bit, like a video call. For lab.sh and test.sh.

stream.py serve <address>               sends to everyone who asks, TCP and UDP
stream.py watch <tcp|udp> <address> <file>
                                        writes what arrives to a file
"""

import socket
import sys
import threading
import time

PORT = 8081
PIECE = b"x" * 100


def send(write):
    try:
        while True:
            write(PIECE)
            time.sleep(0.2)
    except OSError:
        pass


def serve(address):
    calls = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    calls.bind((address, PORT))

    def answer_calls():
        while True:
            _, caller = calls.recvfrom(100)
            threading.Thread(
                target=send, args=(lambda piece: calls.sendto(piece, caller),), daemon=True
            ).start()

    threading.Thread(target=answer_calls, daemon=True).start()
    with socket.create_server((address, PORT)) as downloads:
        while True:
            download, _ = downloads.accept()
            threading.Thread(target=send, args=(download.sendall,), daemon=True).start()


def watch(kind, address, file):
    stream = socket.socket(
        socket.AF_INET, socket.SOCK_STREAM if kind == "tcp" else socket.SOCK_DGRAM
    )
    stream.connect((address, PORT))
    if kind == "udp":
        stream.send(b"hello")
    with open(file, "wb", buffering=0) as out:
        while True:
            try:
                piece = stream.recv(2000)
            except OSError:
                if kind == "tcp":
                    return
                continue
            if not piece:
                return
            out.write(piece)


if __name__ == "__main__":
    if sys.argv[1] == "serve":
        serve(sys.argv[2])
    else:
        watch(*sys.argv[2:])
