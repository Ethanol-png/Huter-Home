# hu-netspeed

The network speed test. It speaks [ndt7](https://www.measurementlab.net/tests/ndt/ndt7/),
the open protocol of Measurement Lab (M-Lab), a non-profit that runs free test
servers.

- `find_server` asks M-Lab for the nearest server. M-Lab publishes every result
  together with the public IP address, so it needs an `Agreed`, which only
  exists after the person said yes.
- `run` measures the delay of the idle line, then ten seconds each of download
  and upload, and the delay while each of them runs.
- `Results` keeps the history on this PC. M-Lab asks for no more than 40 tests a
  day, and `Results` holds to that.

One connection carries each test, as ndt7 prescribes. On lines far above
500 Mbps that can show less than the line can do.

`cargo test -p hu-netspeed` tests against a small server inside the test.
`tests/network/speed.sh` compares with M-Lab's own server and client and with
iperf3 on a line of known speed (Linux, needs root).
