# Compile pour Windows l'IPOPT de la version web : mêmes sources, mêmes correctifs.
# Résultat : une seule bibliothèque, qui ne dépend que de Windows.
#   docker build -f deployment/desktop/ipopt-windows.Dockerfile -o desktop/work/ipopt deployment/desktop
FROM ubuntu:22.04 AS construction
RUN sed -i 's/^# deb-src/deb-src/' /etc/apt/sources.list && apt-get update && apt-get install -y --no-install-recommends \
    cmake dpkg-dev file gcc libc6-dev g++-mingw-w64-x86-64-posix gfortran-mingw-w64-x86-64-posix llvm make
WORKDIR /sources
# Un changement de version de l'archive arrête la construction.
# Les correctifs Debian de MUMPS ne servent qu'aux bibliothèques partagées de Linux.
RUN apt-get source coinor-ipopt=3.11.9-2.2build5 lapack=3.10.0-2ubuntu1 musl=1.2.2-4 \
    && apt-get source --download-only mumps=5.4.1-2 && dpkg-source --skip-patches -x mumps_5.4.1-2.dsc
ENV H=x86_64-w64-mingw32 P=/prefixe
RUN mkdir -p $P/lib $P/include/coin

ARG BUILD_JOBS=1
RUN cmake -S lapack-3.10.0 -B lapack-build -DCMAKE_SYSTEM_NAME=Windows \
      -DCMAKE_C_COMPILER=$H-gcc-posix -DCMAKE_Fortran_COMPILER=$H-gfortran-posix \
      -DCMAKE_BUILD_TYPE=Release -DCMAKE_Fortran_FLAGS_RELEASE=-O2 -DBUILD_TESTING=OFF \
    && make -C lapack-build -j"${BUILD_JOBS:-1}" blas lapack \
    && cp lapack-build/lib/lib*.a $P/lib/

# Version séquentielle en double précision, avec le classement PORD de MUMPS.
# Le générateur d'en-tête s'exécute pendant la construction, donc sous Linux.
RUN cd mumps-5.4.1 && printf '%s\n' \
      'LPORDDIR = $(topdir)/PORD/lib/' 'IPORD = -I$(topdir)/PORD/include/' 'LPORD = -L$(LPORDDIR) -lpord' \
      'ORDERINGSF = -Dpord' 'ORDERINGSC = $(ORDERINGSF)' 'LORDERINGS = $(LPORD)' 'IORDERINGSF =' 'IORDERINGSC = $(IPORD)' \
      'PLAT =' 'LIBEXT = .a' 'OUTC = -o ' 'OUTF = -o ' 'RM = /bin/rm -f' \
      "CC = $H-gcc-posix" "FC = $H-gfortran-posix" "FL = $H-gfortran-posix" "AR = $H-ar vr " "RANLIB = $H-ranlib" \
      'INCSEQ = -I$(topdir)/libseq' 'LIBSEQ = -L$(topdir)/libseq -lmpiseq' 'INCS = $(INCSEQ)' 'LIBS = $(LIBSEQ)' \
      'LIBSEQNEEDED = libseqneeded' "LIBBLAS = -L$P/lib -llapack -lblas" 'CDEFS = -DAdd_' \
      'OPTF = -O2 -fallow-argument-mismatch' 'OPTC = -O2' 'OPTL = -O2' > Makefile.inc \
    && sed -i 's/\$(CC) .* build_mumps_int_def.o -o/gcc build_mumps_int_def.c -o/' src/Makefile \
    && make -C libseq && make d \
    && cp lib/*.a libseq/*.a $P/lib/ && cp include/*.h libseq/*.h $P/include/

RUN cd coinor-ipopt-3.11.9 && ./configure --host=$H --build=x86_64-linux-gnu --prefix=$P \
      --enable-static --disable-shared --disable-pkg-config --disable-linear-solver-loader \
      CC=$H-gcc-posix CXX=$H-g++-posix F77=$H-gfortran-posix \
      ADD_CXXFLAGS=-DHAVE_CSTDDEF ADD_CFLAGS=-DHAVE_CSTDDEF \
      --with-blas="-L$P/lib -lblas -lgfortran -lquadmath" --with-lapack="-L$P/lib -llapack -lblas -lgfortran -lquadmath" \
      --with-mumps-incdir=$P/include \
      --with-mumps-lib="-L$P/lib -ldmumps -lmumps_common -lpord -lmpiseq -lblas -lgfortran -lquadmath" \
      || (tail -60 config.log Ipopt/config.log; false)
RUN cd coinor-ipopt-3.11.9/Ipopt && make -j"${BUILD_JOBS:-1}" && make install

# exp, log et pow de musl suivent le même algorithme que la glibc. Celles de mingw diffèrent
# au dernier chiffre, assez pour déplacer un point de recherche à débit nul.
RUN mkdir math && cd musl-1.2.2/src && touch internal/endian.h internal/features.h && for f in exp exp_data log log_data pow pow_data \
      __math_divzero __math_invalid __math_oflow __math_uflow __math_xflow; do \
      $H-gcc-posix -O2 -std=c99 -ffp-contract=off -fno-builtin -w \
        -Dhidden= -Dweak= -D__BYTE_ORDER=1234 -D__LITTLE_ENDIAN=1234 -D__BIG_ENDIAN=4321 \
        -I../arch/generic -Iinternal -c math/$f.c -o /sources/math/$f.o || exit 1; done

RUN mkdir -p /resultat/lib /resultat/include/coin /resultat/bin /resultat/licences \
    && cp $P/include/coin/IpStdCInterface.h $P/include/coin/IpReturnCodes*.h /resultat/include/coin/ \
    && printf 'LIBRARY ipopt.dll\nEXPORTS\n' > ipopt.def \
    && sed -n 's/.*IPOPT_EXPORT([^)]*) *\([A-Za-z]*\) *(.*/  \1/p' $P/include/coin/IpStdCInterface.h >> ipopt.def \
    && cat ipopt.def && [ "$(grep -c '^  ' ipopt.def)" -ge 8 ] \
    && $H-g++-posix -shared -o /resultat/bin/ipopt.dll ipopt.def math/*.o -L$P/lib -lipopt \
      -ldmumps -lmumps_common -lpord -lmpiseq -llapack -lblas \
      -static -static-libgcc -static-libstdc++ -lgfortran -lquadmath \
    && $H-strip /resultat/bin/ipopt.dll \
    && llvm-dlltool -m i386:x86-64 -d ipopt.def -D ipopt.dll -l /resultat/lib/ipopt.lib \
    && $H-objdump -p /resultat/bin/ipopt.dll | grep 'DLL Name'
RUN cp coinor-ipopt-3.11.9/debian/copyright /resultat/licences/ipopt.txt \
    && cp mumps-5.4.1/debian/copyright /resultat/licences/mumps.txt \
    && cp lapack-3.10.0/debian/copyright /resultat/licences/lapack.txt \
    && cp /usr/share/doc/gcc-mingw-w64-base/copyright /resultat/licences/gcc.txt \
    && cp musl-1.2.2/COPYRIGHT /resultat/licences/musl.txt \
    && cp /usr/share/doc/mingw-w64-common/copyright /resultat/licences/mingw-w64.txt \
    && cp /usr/share/common-licenses/GPL-3 /usr/share/common-licenses/LGPL-2.1 /resultat/licences/

FROM scratch
COPY --from=construction /resultat /
