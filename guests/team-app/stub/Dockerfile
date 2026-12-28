FROM python:3.13-alpine@sha256:2dafa4c95926379dcc636436837cce19e084c7c42cf65f141e011529febca06e
ENV PYTHONDONTWRITEBYTECODE=1 STUB_BIND=0.0.0.0
WORKDIR /stub
COPY contract.py server.py /stub/
CMD ["python", "-B", "server.py"]
