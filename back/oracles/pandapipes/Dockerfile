FROM python:3.12-slim-bookworm@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64
WORKDIR /oracle
COPY pandapipes/requirements.lock ./requirements.lock
RUN python -m pip --disable-pip-version-check --no-cache-dir install --only-binary=:all: --require-hashes -r requirements.lock
COPY oracle_io.py pandapipes/run.py pandapipes/reduce_gaslib.py ./
ENV OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MPLCONFIGDIR=/tmp/matplotlib
ENTRYPOINT ["python", "run.py"]
