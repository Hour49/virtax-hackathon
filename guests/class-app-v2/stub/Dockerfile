FROM python:3.13-alpine@sha256:2dafa4c95926379dcc636436837cce19e084c7c42cf65f141e011529febca06e
RUN pip install --no-cache-dir jsonschema==4.26.0
ENV PYTHONDONTWRITEBYTECODE=1 STUB_BIND=0.0.0.0
WORKDIR /stub
COPY . /stub/
CMD ["python", "-B", "server.py"]
