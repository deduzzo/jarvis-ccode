//! Un endpoint iroh per identità del telefono. Gli indirizzi e la scelta della scoperta
//! appartengono invece a ciascun Mac, anche quando due Mac usano lo stesso relay.

use crate::Identita;
use iroh::address_lookup::{self, AddressLookup, AddressLookupBuilder, DnsAddressLookup, PkarrResolver};
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayMap, RelayMode, RelayUrl, SecretKey};
use n0_future::boxed::BoxStream;
use protocollo::telefono::InvitoQr;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use tokio::sync::{Mutex as MutexAsync, oneshot};
use tokio::task::JoinHandle;

type Pubblici = Arc<Mutex<HashSet<PublicKey>>>;

/// Il telefono chiama soltanto. Non pubblica il proprio indirizzo e cerca su n0
/// solo i Mac che lo consentono, anche se iroh ritenta la ricerca da solo.
#[derive(Debug)]
struct Scoperta<T> {
    pubblici: Pubblici,
    servizio: T,
}

impl<T: AddressLookup> AddressLookup for Scoperta<T> {
    fn resolve(&self, nodo: PublicKey) -> Option<BoxStream<Result<address_lookup::Item, address_lookup::Error>>> {
        if self.pubblici.lock().unwrap_or_else(|e| e.into_inner()).contains(&nodo) {
            self.servizio.resolve(nodo)
        } else {
            None
        }
    }
}

/// Il registro da solo non mantiene attiva la rete.
#[derive(Default)]
struct Posto {
    attivo: Weak<Trasporto>,
    chiusura: Option<JoinHandle<()>>,
}

impl Posto {
    async fn attendi_chiusura(&mut self) {
        // Il compito rimane qui se si annulla chi lo aspetta.
        if let Some(compito) = &mut self.chiusura {
            let _ = compito.await;
            self.chiusura = None;
        }
    }
}

fn posto(telefono: PublicKey) -> Arc<MutexAsync<Posto>> {
    type Registro = HashMap<PublicKey, Weak<MutexAsync<Posto>>>;
    static RETI: LazyLock<Mutex<Registro>> = LazyLock::new(Mutex::default);
    let mut reti = RETI.lock().unwrap_or_else(|e| e.into_inner());
    reti.retain(|_, p| p.strong_count() > 0);
    let voce = reti.entry(telefono).or_default();
    voce.upgrade().unwrap_or_else(|| {
        let p = Arc::new(MutexAsync::default());
        *voce = Arc::downgrade(&p);
        p
    })
}

pub(super) struct Trasporto {
    pub endpoint: Endpoint,
    pubblici: Pubblici,
    _fine: oneshot::Sender<()>,
}

impl Trasporto {
    async fn apri(chiave: SecretKey, fine: oneshot::Sender<()>) -> Result<Self, String> {
        // La mappa dei relay locali resta vuota. A differenza di Disabled questo
        // mantiene attivo il trasporto verso i relay indicati in EndpointAddr.
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Custom(RelayMap::empty()))
            .secret_key(chiave).bind().await.map_err(|e| format!("rete del telefono: {e}"))?;
        let pubblici = Pubblici::default();
        let servizi = endpoint.address_lookup().map_err(|e| e.to_string())?;
        let dns = DnsAddressLookup::n0_dns().into_address_lookup(&endpoint).map_err(|e| e.to_string())?;
        let pkarr = PkarrResolver::n0_dns().into_address_lookup(&endpoint).map_err(|e| e.to_string())?;
        servizi.add(Scoperta { pubblici: pubblici.clone(), servizio: dns });
        servizi.add(Scoperta { pubblici: pubblici.clone(), servizio: pkarr });
        Ok(Self { endpoint, pubblici, _fine: fine })
    }

    pub async fn prepara(id: &Identita, qr: &InvitoQr) -> Result<(Arc<Self>, EndpointAddr), String> {
        let nodo: PublicKey = qr.nodo.parse().map_err(|e| format!("chiave del Mac non valida: {e}"))?;
        let mut addr = EndpointAddr::new(nodo);
        if let Some(u) = &qr.relay {
            let relay: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
            // iroh riusa la connessione per URL. Anche se l'utente omette il punto
            // finale del dominio usiamo lo stesso URL annunciato dal relay di n0.
            let noti = iroh::endpoint::default_relay_mode().relay_map().urls::<Vec<_>>();
            let noto = noti.into_iter().find(|r| r.signature_canonical() == relay.signature_canonical());
            addr = addr.with_relay_url(noto.unwrap_or(relay));
        }
        for i in &qr.ind {
            if let Ok(a) = i.parse() {
                addr = addr.with_ip_addr(a);
            }
        }
        let chiave = SecretKey::from_bytes(&id.segreto);
        let posto = posto(chiave.public());
        let mut stato = posto.lock().await;
        let rete = match stato.attivo.upgrade() {
            Some(rete) => rete,
            None => {
                stato.attendi_chiusura().await;
                let (fine, ultimo) = oneshot::channel();
                let rete = Arc::new(Self::apri(chiave, fine).await?);
                stato.attivo = Arc::downgrade(&rete);
                // L'ultimo Arc libera il mittente anche in caso di errore o annullamento.
                // Fino a close() un nuovo bind deve ritrovare e attendere questo compito.
                let endpoint = rete.endpoint.clone();
                let riservato = posto.clone();
                stato.chiusura = Some(tokio::spawn(async move {
                    let _ = ultimo.await;
                    endpoint.close().await;
                    drop(riservato);
                }));
                rete
            }
        };
        rete.scoperta(nodo, qr.n0 && qr.relay.is_some());
        Ok((rete, addr))
    }

    pub fn scoperta(&self, nodo: PublicKey, n0: bool) {
        let mut pubblici = self.pubblici.lock().unwrap_or_else(|e| e.into_inner());
        if n0 {
            pubblici.insert(nodo);
        } else {
            pubblici.remove(&nodo);
        }
    }

    pub async fn rilascia(self: Arc<Self>) {
        let posto = posto(self.endpoint.id());
        let mut stato = posto.lock().await;
        drop(self);
        if stato.attivo.strong_count() == 0 {
            stato.attendi_chiusura().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::address_lookup::MemoryLookup;
    use std::time::Duration;
    use tokio::net::TcpListener;

    fn invito(relay: Option<String>, n0: bool) -> InvitoQr {
        InvitoQr {
            v: 1, nodo: Identita::nuova().chiave_pubblica(), relay, n0, ind: vec![],
            nome: "Mac".into(), invito: String::new(),
        }
    }

    #[tokio::test]
    async fn un_tentativo_annullato_chiude_la_rete_prima_della_riapertura() {
        let id = Identita::nuova();
        let q = invito(None, false);
        let (prima, _) = Trasporto::prepara(&id, &q).await.unwrap();
        let vecchio = prima.endpoint.clone();
        drop(prima);
        let (dopo, _) = Trasporto::prepara(&id, &q).await.unwrap();
        assert!(vecchio.is_closed());
        assert!(!dopo.endpoint.is_closed());
        dopo.rilascia().await;
    }

    #[tokio::test]
    async fn relay_di_n0_scelto_a_mano_non_sdoppia_il_telefono() {
        let id = Identita::nuova();
        let relay = iroh::endpoint::default_relay_mode().relay_map().urls::<Vec<_>>().pop().unwrap();
        let a = invito(Some(relay.to_string()), true);
        let b = invito(Some(relay.to_string()), false);
        let ((primo, addr_a), (secondo, addr_b)) =
            tokio::try_join!(Trasporto::prepara(&id, &a), Trasporto::prepara(&id, &b)).unwrap();
        assert!(Arc::ptr_eq(&primo, &secondo));
        assert_eq!(addr_a.relay_urls().next(), Some(&relay));
        assert_eq!(addr_b.relay_urls().next(), Some(&relay));
        assert!(primo.endpoint.addr().relay_urls().next().is_none());

        // Si prova il filtro senza mandare richieste a n0.
        let servizio = MemoryLookup::from_endpoint_info([addr_a.clone(), addr_b.clone()]);
        let filtro = Scoperta { pubblici: primo.pubblici.clone(), servizio };
        assert!(filtro.resolve(addr_a.id).is_some());
        assert!(filtro.resolve(addr_b.id).is_none());
        let manuale = InvitoQr { n0: false, relay: Some(relay.to_string().replace("./", "/")), ..a };
        let (terzo, addr) = Trasporto::prepara(&id, &manuale).await.unwrap();
        assert_eq!(addr.relay_urls().next(), Some(&relay));
        assert!(filtro.resolve(addr_a.id).is_none());

        let (diretto, _) = Trasporto::prepara(&id, &invito(None, false)).await.unwrap();
        assert!(Arc::ptr_eq(&diretto, &primo));
        let (altro, _) = Trasporto::prepara(&Identita::nuova(), &b).await.unwrap();
        assert!(!Arc::ptr_eq(&altro, &primo));
        altro.rilascia().await;
        diretto.rilascia().await;
        terzo.rilascia().await;
        primo.rilascia().await;
        assert!(!secondo.endpoint.is_closed());
        secondo.rilascia().await;
    }

    #[tokio::test]
    async fn senza_indirizzi_diretti_contatta_entrambi_i_relay_remoti() {
        // Basta osservare l'apertura dei due socket locali. Nessun servizio esterno.
        let r1 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let r2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let id = Identita::nuova();
        let a = invito(Some(format!("http://{}", r1.local_addr().unwrap())), false);
        let b = invito(Some(format!("http://{}", r2.local_addr().unwrap())), false);
        let (primo, _) = Trasporto::prepara(&id, &a).await.unwrap();
        let (secondo, _) = Trasporto::prepara(&id, &b).await.unwrap();
        assert!(Arc::ptr_eq(&primo, &secondo));

        tokio::select! {
            _ = crate::collega(&id, &a) => panic!("il primo tentativo si è già concluso"),
            _ = crate::collega(&id, &b) => panic!("il secondo tentativo si è già concluso"),
            r = tokio::time::timeout(Duration::from_secs(8), async { tokio::try_join!(r1.accept(), r2.accept()) }) => {
                r.expect("almeno uno dei due relay non è stato contattato").unwrap();
            }
        }
        primo.rilascia().await;
        secondo.rilascia().await;
    }
}
