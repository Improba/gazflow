FROM debian:bookworm@sha256:30482e873082e906a4908c10529180aefb6f77620aea7404b909829fadc5d168
RUN apt-get update && apt-get install -y --no-install-recommends \
    octave=7.3.0-2 ca-certificates curl unzip python3 \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL --retry 3 https://zenodo.org/records/7157808/files/morgen-1.2.zip -o /tmp/morgen.zip \
    && echo 'de7d8f1d526bd5d23cec47f241c5a8ec768d4da830912c5ac904e7fafc0b54f2  /tmp/morgen.zip' | sha256sum -c - \
    && unzip -q /tmp/morgen.zip 'morgen-1.2/morgen.m' 'morgen-1.2/morgen.ini' 'morgen-1.2/models/*' 'morgen-1.2/solvers/*' \
       'morgen-1.2/utils/*' 'morgen-1.2/LICENSE' -d /opt \
    && rm /tmp/morgen.zip \
    && mkdir /opt/morgen-1.2/reductors \
    && sed -i '/^    plot_output(/s/^/    % Headless validation: /' /opt/morgen-1.2/morgen.m
WORKDIR /oracle
COPY oracle_io.py morgen/run.py ./
ENV OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
ENTRYPOINT ["python3", "run.py"]
