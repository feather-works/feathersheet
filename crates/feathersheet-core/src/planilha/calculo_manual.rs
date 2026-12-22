//! Cálculo manual (Fórmulas → Opções de cálculo), F9 e Shift+F9.
//!
//! No modo manual a escrita continua mudando a célula escrita (a fórmula nova
//! calcula ao ser lida, como no Excel), mas a cascata de "sujo" para quem
//! depende dela fica guardada: na aba, em `Sheet::adiadas`; entre abas, em
//! `Workbook::externas_adiadas`. O F9 refaz essas cascatas de uma vez — só o
//! que mudou, não a pasta inteira.
use crate::celulas::refs::Rect;
use crate::planilha::sheet::Sheet;
use crate::planilha::workbook::Workbook;

impl Sheet {
    /// Refaz as cascatas guardadas no modo manual. Devolve se havia alguma.
    fn soltar_adiadas(&self) -> bool {
        let chaves = std::mem::take(&mut *self.adiadas.borrow_mut());
        if chaves.is_empty() {
            return false;
        }
        let manual = self.manual.replace(false);
        self.sujar_celulas(&chaves);
        self.manual.set(manual);
        true
    }

    /// Há mudança esperando o F9 nesta aba.
    pub fn calculo_adiado(&self) -> bool {
        !self.adiadas.borrow().is_empty()
    }
}

impl Workbook {
    pub fn calculo_manual(&self) -> bool {
        self.manual
    }

    /// Liga ou desliga o cálculo manual. Voltar ao automático calcula o que
    /// ficou esperando, como o Excel.
    pub fn definir_calculo_manual(&mut self, manual: bool) {
        self.manual = manual;
        for i in 0..self.len() {
            if let Some(aba) = self.aba_mut(i) {
                aba.sheet.manual.set(manual);
            }
        }
        if !manual {
            self.calcular_agora();
        }
    }

    /// Guarda para o F9 que a aba `mexida` mudou em `alcance` (`None`: não se sabe onde, vale tudo). Uma entrada por
    /// aba, só com as colunas ([`Sheet::sujar_externas_de`] não olha linha): uma por célula escrita fazia o F9
    /// percorrer todas as fórmulas de fora uma vez por célula (8 mil escritas com mil `LET`: 5 s).
    pub(crate) fn adiar_externas(&mut self, mexida: usize, alcance: Option<&[Rect]>) {
        let i = self.externas_adiadas.iter().position(|(m, _)| *m == mexida).unwrap_or_else(|| {
            self.externas_adiadas.push((mexida, Some(Vec::new())));
            self.externas_adiadas.len() - 1
        });
        let guardadas = &mut self.externas_adiadas[i].1;
        let (Some(colunas), Some(novas)) = (guardadas.as_mut(), alcance) else {
            *guardadas = None;
            return;
        };
        for r in novas {
            if colunas.iter().any(|x| x.c0 <= r.c0 && r.c1 <= x.c1) {
                continue;
            }
            let (mut c0, mut c1) = (r.c0, r.c1);
            colunas.retain(|x| {
                let encosta = x.c0 <= c1.saturating_add(1) && c0 <= x.c1.saturating_add(1);
                if encosta {
                    (c0, c1) = (c0.min(x.c0), c1.max(x.c1));
                }
                !encosta
            });
            colunas.push(Rect::new(0, c0, 0, c1));
        }
    }

    /// Há mudança esperando o F9 em alguma aba (o rodapé mostra "Calcular").
    pub fn calculo_pendente_manual(&self) -> bool {
        !self.externas_adiadas.is_empty()
            || (0..self.len()).any(|i| self.aba(i).is_some_and(|a| a.sheet.calculo_adiado()))
    }

    /// F9: calcula tudo o que mudou desde o último cálculo, em todas as abas.
    pub fn calcular_agora(&mut self) {
        for i in 0..self.len() {
            if let Some(aba) = self.aba_mut(i) {
                aba.sheet.sujar_volateis();
            }
            self.calcular_aba(i);
        }
        let manual = std::mem::replace(&mut self.manual, false);
        for (mexida, alcance) in std::mem::take(&mut self.externas_adiadas) {
            self.depois_de_mudar_em(mexida, alcance.as_deref());
        }
        self.manual = manual;
    }

    /// Ctrl+Alt+F9: recalcula todas as fórmulas da pasta, também as que nada mudou. O F9 só refaz o
    /// que está marcado; o valor guardado num arquivo de outro programa (um `#NAME?` de quando o nome
    /// ainda não existia) fica até alguém mexer na célula.
    pub fn calcular_tudo(&mut self) {
        self.sujar_tudo();
        self.calcular_agora();
    }

    /// Marca toda fórmula de toda aba para refazer, sem calcular (o app calcula em fundo).
    pub fn sujar_tudo(&mut self) {
        for i in 0..self.len() {
            if let Some(aba) = self.aba(i) {
                let mut chaves = Vec::new();
                aba.sheet.for_each_formula(&mut |r, c, _| chaves.push(crate::planilha::sheet::Sheet::cell_key(r, c)));
                aba.sheet.sujar_celulas(&chaves);
            }
        }
    }

    /// Shift+F9: só a aba `indice`.
    pub fn calcular_aba(&mut self, indice: usize) {
        if let Some(aba) = self.aba_mut(indice) {
            aba.sheet.sujar_volateis();
            aba.sheet.sujar_ciclos();
            if aba.sheet.soltar_adiadas() {
                aba.versao = crate::planilha::workbook::proxima_versao(aba.versao);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use crate::celulas::values::Value;
    use crate::planilha::workbook::Workbook;

    fn n(v: f64) -> Value {
        Value::Number(v)
    }

    #[test]
    fn manual_espera_o_f9_e_formula_nova_calcula_na_hora() {
        let mut w = Workbook::new();
        w.escrever_celula(0, 0, 0, "2".into());
        w.escrever_celula(0, 0, 1, "=A1*10".into());
        assert_eq!(w.valor(0, 0, 1), n(20.0));
        w.definir_calculo_manual(true);
        w.escrever_celula(0, 0, 0, "3".into());
        assert_eq!(w.valor(0, 0, 0), n(3.0), "a célula escrita muda");
        assert_eq!(w.valor(0, 0, 1), n(20.0), "quem depende espera o F9");
        assert!(w.calculo_pendente_manual());
        // Fórmula nova calcula na hora, com os valores de agora.
        w.escrever_celula(0, 1, 1, "=A1+1".into());
        assert_eq!(w.valor(0, 1, 1), n(4.0));
        w.calcular_agora();
        assert_eq!(w.valor(0, 0, 1), n(30.0));
        assert!(!w.calculo_pendente_manual());
    }

    /// Muitas escritas no manual viram uma entrada por aba com as colunas mexidas, e o F9 recalcula quem lê de outra
    /// aba, quem usa `LET` e só eles.
    #[test]
    fn escritas_no_manual_juntam_as_colunas_e_o_f9_recalcula_quem_le_de_fora() {
        let mut w = Workbook::new();
        w.inserir_aba("Outra", 1);
        w.escrever_celula(1, 0, 0, "=SOMA(Planilha1!A1:A50)".into());
        w.escrever_celula(1, 1, 0, "=Planilha1!C1*2".into());
        w.escrever_celula(1, 2, 0, "=Planilha1!H1+0".into());
        w.escrever_celula(0, 0, 9, "=LET(x;C1;x+1)".into());
        // Lidas antes, como a tela faz: o que nunca foi lido calcula na hora.
        assert_eq!([w.valor(1, 0, 0), w.valor(1, 1, 0), w.valor(1, 2, 0), w.valor(0, 0, 9)], [n(0.0), n(0.0), n(0.0), n(1.0)]);
        w.definir_calculo_manual(true);
        for r in 0..50 {
            for c in [2, 0, 1, 4] {
                w.escrever_celula(0, r, c, "3".into());
            }
        }
        let mut colunas: Vec<(u32, u32)> = w.externas_adiadas[0].1.as_ref().unwrap().iter().map(|r| (r.c0, r.c1)).collect();
        colunas.sort_unstable();
        assert_eq!((w.externas_adiadas.len(), colunas), (1, vec![(0, 2), (4, 4)]));
        assert_eq!(w.valor(1, 0, 0), n(0.0), "espera o F9");
        w.calcular_agora();
        assert_eq!([w.valor(1, 0, 0), w.valor(1, 1, 0), w.valor(1, 2, 0), w.valor(0, 0, 9)], [n(150.0), n(6.0), n(0.0), n(4.0)]);
        // Não saber onde mudou vale por tudo, e nada depois estreita isso.
        w.adiar_externas(0, None);
        w.adiar_externas(0, Some(&[crate::celulas::refs::Rect::new(0, 0, 0, 0)]));
        assert!(w.externas_adiadas[0].1.is_none());
    }

    #[test]
    fn volateis_so_mudam_em_recalculo_da_pasta() {
        let mut w = Workbook::new();
        w.escrever_celula(0, 0, 0, "=ALEATÓRIO()".into());
        w.escrever_celula(0, 0, 2, "=A1*2".into());
        let v0 = w.valor(0, 0, 0);
        let d0 = w.valor(0, 0, 2);
        for _ in 0..50 {
            assert_eq!(w.valor(0, 0, 0), v0, "leitura repetida não sorteia");
            assert_eq!(w.valor(0, 0, 2), d0);
            let _ = w.aba(0).unwrap().sheet.calculo_pendente(0, 0);
        }
        w.escrever_celula(0, 5, 5, "7".into());
        let v1 = w.valor(0, 0, 0);
        assert_ne!(v1, v0, "editar outra célula recalcula a pasta");
        assert_eq!(w.valor(0, 0, 0), v1);
        w.calcular_agora();
        let v2 = w.valor(0, 0, 0);
        assert_ne!(v2, v1, "F9 sorteia de novo");
        assert_eq!(w.valor(0, 0, 0), v2);
        assert_eq!(w.valor(0, 0, 2), Value::Number(match v2 { Value::Number(x) => x * 2.0, _ => f64::NAN }));
    }

    #[test]
    fn manual_entre_abas_e_volta_ao_automatico() {
        let mut w = Workbook::new();
        let dados = w.criar_aba("Dados");
        w.escrever_celula(dados, 0, 0, "5".into());
        w.escrever_celula(0, 0, 0, "=Dados!A1*2".into());
        assert_eq!(w.valor(0, 0, 0), n(10.0));
        w.definir_calculo_manual(true);
        w.escrever_celula(dados, 0, 0, "6".into());
        assert_eq!(w.valor(0, 0, 0), n(10.0));
        // Shift+F9 na aba Dados não mexe na outra.
        w.calcular_aba(dados);
        assert_eq!(w.valor(0, 0, 0), n(10.0));
        w.definir_calculo_manual(false);
        assert_eq!(w.valor(0, 0, 0), n(12.0));
    }
}
