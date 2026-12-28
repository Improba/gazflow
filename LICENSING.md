# GazFlow licensing

GazFlow is **source-available**. The code is public in this repository.

- **Free** for individuals and academic research
- **Commercial licence required** for any company or organisation

The licence does **not** meet the OSI definition of open source. Neither the AGPL nor the MIT licence applies to enterprise use.

## 1. Public licence (free)

Read the full [GazFlow Public License v1.0](LICENSE).

### Permitted free use

| User | Examples |
|--------|----------|
| **Individual** | Personal project, training, technology watch, hobby contributions |
| **Teaching or research** | University, public laboratory, course, thesis (non-commercial use) |
| **Student or researcher** | Academic use, including on an institution's workstation |

You may install, modify, run and share the software under the same licence terms.

### Uses requiring a commercial licence

| User | Examples |
|--------|----------|
| **Company** | SAS, SARL, SA, EURL, etc. |
| **Public body or local authority** | GRDF, gas transmission operator, municipal utility, metropolitan authority, DREAL, etc. |
| **Association engaged in professional activities** | Use to provide services or conduct economic activities |
| **Service provider or IT services company** | Deployment at a customer's site, product integration |
| **Employee or contractor** | Any use **on behalf of** one of the organisations above |

**Rule of thumb**. Any use outside personal or non-commercial academic use falls under the licence's definition of **Enterprise** and requires a contract.

### Evaluation period

A company may **evaluate** GazFlow internally for **30 days** without a licence. After that, it must stop using the software or obtain a commercial licence.

## 2. Commercial licence (enterprises)

All enterprise use beyond the evaluation period requires a commercial licence.

The rights and services include the following.

- Production deployment (internal, SaaS, appliance)
- Modification without a publication requirement
- Integration into services or products, subject to the contract
- Support and updates, depending on the offer

See the [draft commercial agreement](COMMERCIAL-LICENSE.md).

**Contact** `licensing@improba.fr`

## 3. Summary

| Situation | Licence | Cost |
|-----------|---------|------|
| Engineer conducting a personal GasLib study at home in the evening | Public | Free |
| Master's degree or doctoral thesis at a university | Public | Free |
| Startup simulating its network in production | **Commercial** | Paid |
| GRDF, gas transmission operator, engineering consultancy, IT services company | **Commercial** | Paid |
| Local authority or public operator | **Commercial** | Paid |
| Internal 3-week proof of concept at a customer's site | Evaluation (30 days) | Free |
| Internal 2-month proof of concept at a customer's site | **Commercial** | Paid |

> If in doubt, email `licensing@improba.fr` **before** deployment.

## 4. Third-party dependencies

Cesium, Quasar, Axum and other dependencies retain their own licences (Apache-2.0, MIT, etc.). See `Cargo.lock` and `package-lock.json`.

The desktop application redistributes IPOPT (EPL), MUMPS (CeCILL-C) and their libraries. Their licence texts and source code locations are installed with the application. See [IPOPT and licences](deployment/README.md#ipopt-and-licensing).

## 5. History

- v1.0 (10 July 2026) replaces MIT and the proposed AGPL licence. Improba is the sole rights holder.
