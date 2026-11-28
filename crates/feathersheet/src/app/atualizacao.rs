//! Procurar atualizações: quando o usuário clica e, se ele ligar (Primeiros passos ou Configurações →
//! Sobre; vem desligado), ao abrir, no máximo uma vez por dia. Havendo versão nova, um cartão no meio da grade oferece
//! Novidades / Depois / Atualizar.
//!
//! Privacidade: a consulta só **lê** do GitHub qual é a versão mais nova
//! (`api.github.com/repos/feather-works/feathersheet/releases`, pré-lançamentos inclusive); nada da
//! pessoa ou das planilhas é enviado. Quem consulta e baixa é o `curl` do próprio
//! sistema (Linux, macOS e Windows 10/11 já trazem). O `reqwest` do app só serve ao
//! FeatherQuery ▸ Da Web, quando o próprio usuário pede.
//!
//! Instalar acontece **à vista**: o app grava um roteiro comentado e abre o
//! terminal do sistema com ele. A pessoa vê cada passo (baixar, conferir o SHA-256
//! contra o `SHA256SUMS` publicado, instalar por cima) e, no `.deb`, digita a
//! senha no próprio terminal — o app nunca toca nela.

use std::path::Path;
use std::process::Command;

pub const REPOSITORIO: &str = "feather-works/feathersheet";
pub const PAGINA_VERSOES: &str = "https://github.com/feather-works/feathersheet/releases";

/// Versão deste executável.
pub fn versao_atual() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Uma versão publicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    /// Sem o `v` da tag (`0.0.3`).
    pub versao: String,
    /// O que mudou (texto do release).
    pub notas: String,
    /// Página do release no GitHub.
    pub pagina: String,
}

/// Como o FeatherSheet foi instalado nesta máquina (decide como atualizar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instalacao {
    /// Pacote `.deb` (`/usr/bin/feathersheet`): `sudo apt install` por cima.
    Deb,
    /// `.tar.gz` com `instalar.sh` (`~/.local/bin`): troca sem senha.
    PastaDoUsuario,
    /// Instalador do Windows (`Arquivos de Programas\FeatherWorks\FeatherSheet`; até a v0.2.6,
    /// `%LOCALAPPDATA%\Programs\FeatherSheet`).
    Windows,
    /// `FeatherSheet.app` no macOS.
    Mac,
    /// Compilado à mão ou copiado para outro lugar: só o link da página de versões.
    Desconhecida,
}

impl Instalacao {
    /// Nome do arquivo publicado no release `versao` (sem o `v`) para esta instalação. O `.dmg` leva a versão
    /// e o processador desta cópia (`.github/workflows/macos.yml`), desde a v0.3.3 (#167).
    pub fn arquivo(self, versao: &str) -> Option<String> {
        match self {
            Self::Deb => Some("feathersheet-linux-amd64.deb".into()),
            Self::PastaDoUsuario => Some("feathersheet-linux-x86_64.tar.gz".into()),
            Self::Windows => Some("FeatherSheet-windows-x64.exe".into()),
            Self::Mac => Some(dmg(versao, cfg!(target_arch = "aarch64"))),
            Self::Desconhecida => None,
        }
    }

    /// Frase curta para a tela: como esta cópia foi instalada.
    pub fn descricao(self) -> &'static str {
        match self {
            Self::Deb => tr!("Instalado pelo pacote .deb"),
            Self::PastaDoUsuario => tr!("Instalado na pasta do usuário (.tar.gz)"),
            Self::Windows => tr!("Instalado pelo instalador do Windows"),
            Self::Mac => tr!("Instalado em Aplicativos (macOS)"),
            Self::Desconhecida => tr!("Cópia compilada ou fora da pasta de instalação"),
        }
    }

    /// Se a atualização pede a senha de administrador.
    pub fn pede_senha(self) -> bool {
        matches!(self, Self::Deb)
    }
}

/// `FeatherSheet-0.4.0-macos-apple-silicon.dmg` ou `…-macos-intel.dmg`.
fn dmg(versao: &str, apple_silicon: bool) -> String {
    format!("FeatherSheet-{versao}-macos-{}.dmg", if apple_silicon { "apple-silicon" } else { "intel" })
}

/// Descobre a instalação pelo caminho do executável (`casa` = pasta do usuário).
/// Só compara texto, para valer igual em qualquer sistema (e nos testes).
pub fn instalacao_de(exe: &Path, casa: Option<&Path>) -> Instalacao {
    let texto = exe.to_string_lossy().replace('\\', "/");
    let minusculo = texto.to_lowercase();
    if (minusculo.contains("/programs/feathersheet/") || minusculo.contains("/featherworks/feathersheet/"))
        && minusculo.ends_with(".exe") {
        return Instalacao::Windows;
    }
    if texto.contains(".app/Contents/MacOS/") {
        return Instalacao::Mac;
    }
    if texto == "/usr/bin/feathersheet" {
        return Instalacao::Deb;
    }
    if let Some(casa) = casa {
        let local = casa.join(".local/bin/feathersheet");
        if exe == local {
            return Instalacao::PastaDoUsuario;
        }
    }
    Instalacao::Desconhecida
}

/// A instalação deste executável.
pub fn instalacao_atual() -> Instalacao {
    let exe = std::env::current_exe().ok();
    let casa = std::env::var_os("HOME").map(std::path::PathBuf::from);
    exe.map_or(Instalacao::Desconhecida, |e| instalacao_de(&e, casa.as_deref()))
}

/// `"v0.1.10"` → `(0, 1, 10)`; aceita com ou sem `v` e ignora sufixos (`-alpha`).
fn numeros(versao: &str) -> Option<(u32, u32, u32)> {
    let v = versao.trim().trim_start_matches(['v', 'V']);
    let v = v.split(['-', '+']).next()?;
    let mut p = v.split('.').map(|x| x.parse::<u32>().ok());
    Some((p.next()??, p.next().flatten().unwrap_or(0), p.next().flatten().unwrap_or(0)))
}

/// `outra` é mais nova que `atual`?
pub fn mais_nova(atual: &str, outra: &str) -> bool {
    matches!((numeros(atual), numeros(outra)), (Some(a), Some(b)) if b > a)
}

/// Lê um lançamento da API do GitHub (um item de `releases`).
#[cfg(test)]
pub fn ler_lancamento(json: &str) -> Option<Lancamento> {
    lancamento_de(&serde_json::from_str(json).ok()?)
}

/// A versão mais nova da lista `releases` (pré-lançamentos inclusive; rascunhos não).
pub fn ler_lista(json: &str) -> Option<Lancamento> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.as_array()?.iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(lancamento_de)
        .max_by_key(|l| numeros(&l.versao))
}

fn lancamento_de(v: &serde_json::Value) -> Option<Lancamento> {
    let tag = v.get("tag_name")?.as_str()?;
    numeros(tag)?;
    // A versão entra no roteiro de instalação (bash) sem aspas: só letras, dígitos,
    // ponto e hífen (`0.2.1`, `0.3.0-alpha`), nada que o shell interprete (#128).
    if !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    Some(Lancamento {
        versao: tag.trim_start_matches(['v', 'V']).to_owned(),
        notas: v.get("body").and_then(|b| b.as_str()).unwrap_or_default().to_owned(),
        pagina: v.get("html_url").and_then(|b| b.as_str()).unwrap_or(PAGINA_VERSOES).to_owned(),
    })
}

fn curl() -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Sem piscar uma janela de console.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Consulta a versão mais nova publicada (bloqueia; chamar fora da thread da janela).
pub fn consultar() -> Result<Lancamento, String> {
    let url = format!("https://api.github.com/repos/{REPOSITORIO}/releases?per_page=15");
    let saida = curl()
        .args(["-fsSL", "--max-time", "20", "-H", "Accept: application/vnd.github+json", "-H"])
        .arg(format!("User-Agent: FeatherSheet/{}", versao_atual()))
        .arg(&url)
        .output()
        .map_err(|_| tr!("Não encontrei o programa curl neste sistema para consultar o GitHub.").to_owned())?;
    if !saida.status.success() {
        return Err(tr!("Não consegui falar com o GitHub. Confira a conexão e tente de novo.").to_owned());
    }
    ler_lista(&String::from_utf8_lossy(&saida.stdout))
        .ok_or_else(|| tr!("O GitHub respondeu, mas não reconheci a versão publicada.").to_owned())
}

fn url_arquivo(versao: &str, arquivo: &str) -> String {
    format!("https://github.com/{REPOSITORIO}/releases/download/v{versao}/{arquivo}")
}

/// Roteiro comentado que o terminal executa: (nome do arquivo, conteúdo).
/// `pid` = este processo (Windows e macOS esperam o app fechar antes de trocar).
pub fn roteiro(inst: Instalacao, versao: &str, pid: u32) -> Option<(String, String)> {
    let arquivo = inst.arquivo(versao)?;
    let arquivo = arquivo.as_str();
    let url = url_arquivo(versao, arquivo);
    // O `SHA256SUMS` não traz os `.dmg`: cada um tem o seu `.dmg.sha256` (mesma linha "soma  nome").
    let somas = if inst == Instalacao::Mac { url_arquivo(versao, &format!("{arquivo}.sha256")) } else { url_arquivo(versao, "SHA256SUMS") };
    let cabecalho = |c: &str| {
        format!(
            "{c} Atualização do FeatherSheet para a versão {versao}.\n\
             {c} Tudo o que acontece está neste arquivo: só baixa do GitHub\n\
             {c} (github.com/{REPOSITORIO}), confere e instala por cima.\n\
             {c} Nada sobre você ou suas planilhas é enviado.\n"
        )
    };
    let unix = |passos: &str| {
        format!(
            "#!/bin/bash\n{}\npassos() {{\n  set -e\n  pasta=\"$(mktemp -d)\"\n  cd \"$pasta\"\n\
             \n  echo \"== Baixando a versão {versao} do GitHub\"\n  curl -fL --progress-bar -o {arquivo} {url}\n  curl -fsSL -o SHA256SUMS {somas}\n\
             \n  echo \"== Conferindo se o arquivo é exatamente o publicado\"\n  grep \" {arquivo}\\$\" SHA256SUMS | {soma} -c -\n\
             {passos}}}\n\
             \nif passos; then\n  echo\n  echo \"Pronto: FeatherSheet {versao} instalado.\"\nelse\n  echo\n  echo \"Algo deu errado; a versão instalada continua a mesma.\"\nfi\nread -r -p \"Pressione Enter para fechar esta janela. \" _\n",
            cabecalho("#"),
            soma = if inst == Instalacao::Mac { "shasum -a 256" } else { "sha256sum" },
        )
    };
    Some(match inst {
        Instalacao::Deb => ("feathersheet-atualizar.sh".into(), unix(
            "\n  echo \"== Instalando por cima da versão atual (o apt pede sua senha)\"\n  sudo apt install -y \"./{a}\"\n  echo \"Feche o FeatherSheet e abra de novo para usar a versão nova.\"\n"
                .replace("{a}", arquivo).as_str(),
        )),
        Instalacao::PastaDoUsuario => ("feathersheet-atualizar.sh".into(), unix(
            &format!("\n  echo \"== Trocando os arquivos em ~/.local (sem senha)\"\n  tar xzf {arquivo}\n  \"./feathersheet-{versao}/instalar.sh\"\n  echo \"Feche o FeatherSheet e abra de novo para usar a versão nova.\"\n"),
        )),
        Instalacao::Mac => ("feathersheet-atualizar.command".into(), unix(
            &format!(
                "\n  echo \"== Esperando o FeatherSheet fechar (feche a janela dele)\"\n  while kill -0 {pid} 2>/dev/null; do sleep 1; done\n\
                 \n  echo \"== Copiando para Aplicativos\"\n  ponto=\"$(mktemp -d)\"\n  hdiutil attach -nobrowse -quiet -mountpoint \"$ponto\" {arquivo}\n  rm -rf /Applications/FeatherSheet.app.novo\n  cp -R \"$ponto/FeatherSheet.app\" /Applications/FeatherSheet.app.novo\n  hdiutil detach -quiet \"$ponto\"\n  rm -rf /Applications/FeatherSheet.app\n  mv /Applications/FeatherSheet.app.novo /Applications/FeatherSheet.app\n  open /Applications/FeatherSheet.app\n"
            ),
        )),
        Instalacao::Windows => ("feathersheet-atualizar.ps1".into(), format!(
            "{}\n$ErrorActionPreference = 'Stop'\ntry {{\n\
             \x20 $pasta = Join-Path $env:TEMP 'feathersheet-{versao}'\n  New-Item -ItemType Directory -Force $pasta | Out-Null\n\
             \x20 $instalador = Join-Path $pasta '{arquivo}'\n\
             \n  Write-Host '== Baixando a versão {versao} do GitHub'\n  Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile $instalador\n  Invoke-WebRequest -UseBasicParsing -Uri '{somas}' -OutFile (Join-Path $pasta 'SHA256SUMS')\n\
             \n  Write-Host '== Conferindo se o arquivo é exatamente o publicado'\n  $linha = Select-String -Path (Join-Path $pasta 'SHA256SUMS') -Pattern ' {arquivo}$' | Select-Object -First 1\n  $esperado = $linha.Line.Split(' ')[0].ToLower()\n  $obtido = (Get-FileHash $instalador -Algorithm SHA256).Hash.ToLower()\n  if ($obtido -ne $esperado) {{ throw 'O arquivo baixado não confere com o publicado.' }}\n\
             \n  Write-Host '== Esperando o FeatherSheet fechar (feche a janela dele)'\n  Wait-Process -Id {pid} -ErrorAction SilentlyContinue\n\
             \n  Write-Host '== Instalando por cima da versão atual'\n  Start-Process -FilePath $instalador -ArgumentList '/S' -Wait\n  Start-Process (Join-Path $env:ProgramFiles 'FeatherWorks\\FeatherSheet\\feathersheet.exe')\n  Write-Host ''\n  Write-Host 'Pronto: FeatherSheet {versao} instalado.'\n\
             }} catch {{\n  Add-Type -AssemblyName PresentationFramework\n  [System.Windows.MessageBox]::Show(\"Algo deu errado; a versão instalada continua a mesma. ($_)\", 'FeatherSheet') | Out-Null\n}}\n",
            cabecalho("#"),
        )),
        Instalacao::Desconhecida => return None,
    }).map(|(nome, texto)| (nome, roteiro_na_lingua(texto, versao)))
}

/// As frases que o roteiro mostra a quem atualiza, em português (a chave do dicionário).
/// A mais comprida vem antes da que é o começo dela.
const FRASES_DO_ROTEIRO: [&str; 12] = [
    "== Baixando a versão {versao} do GitHub",
    "== Conferindo se o arquivo é exatamente o publicado",
    "== Copiando para Aplicativos",
    "== Esperando o FeatherSheet fechar (feche a janela dele)",
    "== Instalando por cima da versão atual (o apt pede sua senha)",
    "== Instalando por cima da versão atual",
    "== Trocando os arquivos em ~/.local (sem senha)",
    "Algo deu errado; a versão instalada continua a mesma.",
    "Feche o FeatherSheet e abra de novo para usar a versão nova.",
    "Pronto: FeatherSheet {versao} instalado.",
    "Pressione Enter para fechar esta janela.",
    "O arquivo baixado não confere com o publicado.",
];

/// Troca as frases do roteiro pelas da língua do app. Aspas saem da tradução: a frase vai
/// dentro de `echo "…"` (bash) e de `'…'` (PowerShell), e uma aspa a mais quebraria o roteiro.
fn roteiro_na_lingua(mut texto: String, versao: &str) -> String {
    for frase in FRASES_DO_ROTEIRO {
        let traduzida = tr!(frase);
        if traduzida == frase { continue; }
        let limpa = traduzida.replace('\'', "\u{2019}").replace(['"', '`', '$', '\\'], "");
        texto = texto.replace(&frase.replace("{versao}", versao), &limpa.replace("{versao}", versao));
    }
    texto
}

/// Grava o roteiro na pasta temporária e abre o terminal do sistema com ele.
pub fn abrir_no_terminal(inst: Instalacao, versao: &str) -> Result<(), String> {
    let (nome, texto) = roteiro(inst, versao, std::process::id())
        .ok_or_else(|| tr!("Esta cópia não foi instalada por um pacote: baixe pela página de versões.").to_owned())?;
    // Pasta nova só deste processo (0700 no Unix): com nome fixo em /tmp, outro usuário da
    // máquina podia criar o arquivo antes e trocar o roteiro enquanto o sudo pede a senha.
    let pasta = std::env::temp_dir().join(format!("feathersheet-atualizar-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    let mut criar = std::fs::DirBuilder::new();
    #[cfg(unix)]
    { use std::os::unix::fs::DirBuilderExt; criar.mode(0o700); }
    criar.create(&pasta).map_err(|e| trf!("Não consegui gravar o roteiro: {e}"))?;
    let caminho = pasta.join(nome);
    std::fs::OpenOptions::new().write(true).create_new(true).open(&caminho)
        .and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))
        .map_err(|e| trf!("Não consegui gravar o roteiro: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&caminho, std::fs::Permissions::from_mode(0o755));
    }
    let arq = caminho.to_string_lossy().into_owned();
    match inst {
        Instalacao::Windows => {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &arq]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Sem janela de console (pedido do usuário, 11/11): o roteiro roda escondido e,
                // se falhar, mostra uma caixa de mensagem.
                c.creation_flags(0x0800_0000);
            }
            c.spawn().map(|_| ()).map_err(|e| trf!("Não consegui abrir o PowerShell: {e}"))
        }
        Instalacao::Mac => Command::new("open").args(["-a", "Terminal", &arq]).spawn().map(|_| ())
            .map_err(|e| trf!("Não consegui abrir o Terminal: {e}")),
        _ => {
            // O primeiro terminal que existir. Cada um tem o seu jeito de receber o comando.
            let tentativas: [(&str, &[&str]); 7] = [
                ("x-terminal-emulator", &["-e", "bash"]),
                ("gnome-terminal", &["--", "bash"]),
                ("kgx", &["--", "bash"]),
                ("konsole", &["-e", "bash"]),
                ("xfce4-terminal", &["-x", "bash"]),
                ("tilix", &["-e", "bash"]),
                ("xterm", &["-e", "bash"]),
            ];
            for (prog, args) in tentativas {
                if Command::new(prog).args(args).arg(&arq).spawn().is_ok() {
                    return Ok(());
                }
            }
            Err(trf!("Não achei um terminal para abrir. Rode à mão: bash {arq}"))
        }
    }
}

/// Abre um endereço no navegador padrão (página de versões).
pub fn abrir_endereco(url: &str) {
    // `rundll32` abre no programa padrão sem piscar um console (o `cmd /C
    // start` abria uma janela de cmd no Windows).
    let _ = if cfg!(windows) {
        Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(url).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
}

/// O que a seção Sobre mostra.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Estado {
    #[default]
    Parado,
    Procurando,
    EmDia,
    Disponivel(Lancamento),
    /// O terminal foi aberto com o roteiro.
    Instalando(String),
    Erro(String),
}

#[derive(Debug, Clone)]
pub enum Evento {
    Procurar,
    Resultado(Result<Lancamento, String>),
    /// A consulta da abertura (sem mexer na seção Sobre se der erro).
    ResultadoSozinho(Result<Lancamento, String>),
    Instalar,
    AbrirPagina,
    /// "Depois": fecha o cartão até a próxima abertura.
    Depois,
    /// Liga/desliga a consulta ao abrir.
    ProcurarAoAbrir(bool),
}

/// Um dia entre as consultas automáticas.
const INTERVALO_CONSULTA_S: u64 = 24 * 60 * 60;

/// A consulta da abertura vale agora? (ligada e há mais de um dia da última).
pub fn consultar_ao_abrir(ligada: bool, ultima_s: u64, agora_s: u64) -> bool {
    ligada && agora_s.saturating_sub(ultima_s) >= INTERVALO_CONSULTA_S
}

use super::{App, Msg};
use pelicano::Task;

fn agora_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl App {
    /// Na abertura: consulta o GitHub em segundo plano se a pessoa deixou e já passou um dia.
    pub(super) fn procurar_atualizacao_ao_abrir(&mut self) -> Task<Msg> {
        // Foto do cartão: `FEATHERSHEET_CAPTURAR_ATUALIZACAO=0.9.0` finge essa versão publicada.
        if let Ok(v) = std::env::var("FEATHERSHEET_CAPTURAR_ATUALIZACAO") {
            self.aviso_atualizacao = Some(Lancamento { versao: v, notas: String::new(), pagina: PAGINA_VERSOES.to_owned() });
            return Task::none();
        }
        // Snap e Flatpak: a loja atualiza sozinha (o Flathub não aceita app que se atualiza).
        let pela_loja = std::env::var_os("SNAP").is_some() || std::env::var_os("FLATPAK_ID").is_some();
        if cfg!(test) || pela_loja || std::env::var_os("FEATHERSHEET_CAPTURAR").is_some()
            || !consultar_ao_abrir(self.config.procurar_atualizacoes, self.config.ultima_procura_atualizacao, agora_s())
        {
            return Task::none();
        }
        self.config.ultima_procura_atualizacao = agora_s();
        self.config.gravar();
        Task::perform(
            async { tokio::task::spawn_blocking(consultar).await.unwrap_or_else(|e| Err(e.to_string())) },
            |r| Msg::Atualizacao(Evento::ResultadoSozinho(r)),
        )
    }

    /// Cartão no meio da grade quando há versão nova (como o aviso do VS Code).
    pub(super) fn cartao_atualizacao(&self) -> Option<pelicano::Element<'_, Msg>> {
        use super::*;
        let l = self.aviso_atualizacao.as_ref()?;
        let ev = Msg::Atualizacao;
        let inst = instalacao_atual();
        let mut acoes = row![
            button(text(tr!("Novidades")).size(12)).padding([6, 12]).style(estilo_botao_secundario).on_press(ev(Evento::AbrirPagina)),
            pelicano::Space::new(Length::FILL, 0.0),
            button(text(tr!("Depois")).size(12)).padding([6, 12]).style(estilo_botao_secundario).on_press(ev(Evento::Depois)),
        ].spacing(8).align(pelicano::Align::Center);
        if inst.arquivo(&l.versao).is_some() {
            let rotulo = if matches!(inst, Instalacao::Windows | Instalacao::Mac) { tr!("Atualizar e reiniciar") } else { tr!("Atualizar") };
            acoes = acoes.push(button(text(rotulo).size(12)).padding([6, 14]).style(estilo_botao_primario).on_press(ev(Evento::Instalar)));
        }
        let corpo = pelicano::column![
            row![
                feather_ui::icones::icone("refresh", 18.0),
                text(trf!("FeatherSheet {}", l.versao)).size(14).font(pelicano::Font { weight: 700, ..Default::default() }),
            ].spacing(8).align(pelicano::Align::Center),
            text(trf!("v{} → {}", versao_atual(), l.versao)).size(11.5).color(COR_TEXTO_MUTED()),
            text(tr!("Há uma versão nova do FeatherSheet, com correções e novidades.")).size(12),
            acoes,
        ].spacing(8);
        Some(pelicano::container(corpo).padding([14, 16]).width(Length::Fixed(360.0)).style(|_| pelicano::Style {
            background: Some(pelicano::Background::Color(COR_PAINEL_FAIXA())),
            border: pelicano::Border { color: COR_AZUL_ACENTO(), width: 1.0, radius: [10.0; 4] },
            ..Default::default()
        }).into())
    }

    pub(super) fn evento_atualizacao(&mut self, e: Evento) -> Task<Msg> {
        match e {
            Evento::Procurar => {
                self.atualizacao = Estado::Procurando;
                // O curl roda fora da thread da janela.
                return Task::perform(
                    async { tokio::task::spawn_blocking(consultar).await.unwrap_or_else(|e| Err(e.to_string())) },
                    |r| Msg::Atualizacao(Evento::Resultado(r)),
                );
            }
            Evento::Resultado(Ok(l)) => {
                self.atualizacao = if mais_nova(versao_atual(), &l.versao) { Estado::Disponivel(l) } else { Estado::EmDia };
            }
            Evento::Resultado(Err(e)) => self.atualizacao = Estado::Erro(e),
            Evento::ResultadoSozinho(Ok(l)) if mais_nova(versao_atual(), &l.versao) => {
                self.aviso_atualizacao = Some(l.clone());
                self.atualizacao = Estado::Disponivel(l);
            }
            // Sem conexão ou já na mais nova: a abertura segue calada.
            Evento::ResultadoSozinho(_) => {}
            Evento::Depois => self.aviso_atualizacao = None,
            Evento::ProcurarAoAbrir(ligada) => {
                self.config.procurar_atualizacoes = ligada;
                self.config.gravar();
            }
            Evento::Instalar => {
                if let Estado::Disponivel(l) = &self.atualizacao {
                    let inst = instalacao_atual();
                    let versao = l.versao.clone();
                    self.atualizacao = match abrir_no_terminal(inst, &versao) {
                        Ok(()) if inst.pede_senha() => Estado::Instalando(trf!(
                            "O terminal abriu com cada passo à vista. Digite sua senha lá; depois feche e abra o FeatherSheet de novo.")),
                        Ok(()) if inst == Instalacao::Windows => Estado::Instalando(
                            tr!("Baixando a atualização em segundo plano: o FeatherSheet fecha e a versão nova abre sozinha.").to_owned()),
                        Ok(()) if inst == Instalacao::Mac => Estado::Instalando(
                            tr!("O terminal abriu e está baixando. Feche o FeatherSheet quando ele pedir: a versão nova abre sozinha.").to_owned()),
                        Ok(()) => Estado::Instalando(
                            tr!("O terminal abriu com cada passo à vista. Depois feche e abra o FeatherSheet de novo.").to_owned()),
                        Err(e) => Estado::Erro(e),
                    };
                    self.aviso_atualizacao = None;
                    // Windows/macOS: o roteiro espera o app fechar, instala e abre a versão nova.
                    // O fechar normal pergunta antes se há algo sem salvar.
                    if matches!(self.atualizacao, Estado::Instalando(_)) && matches!(inst, Instalacao::Windows | Instalacao::Mac) {
                        if let Some(id) = self.janelas.principal {
                            return Task::done(Msg::Fechar(id));
                        }
                    }
                }
            }
            Evento::AbrirPagina => {
                // O endereço vem da API do GitHub: só abre se for página do próprio repositório.
                let url = match &self.atualizacao {
                    Estado::Disponivel(l) if l.pagina.starts_with("https://github.com/feather-works/feathersheet/") => l.pagina.clone(),
                    _ => PAGINA_VERSOES.to_owned(),
                };
                abrir_endereco(&url);
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn reconhece_cada_instalacao() {
        let casa = PathBuf::from("/home/ana");
        let i = |p: &str| instalacao_de(Path::new(p), Some(&casa));
        assert_eq!(i("/usr/bin/feathersheet"), Instalacao::Deb);
        assert_eq!(i("/home/ana/.local/bin/feathersheet"), Instalacao::PastaDoUsuario);
        assert_eq!(i(r"C:\Users\Ana\AppData\Local\Programs\FeatherSheet\feathersheet.exe"), Instalacao::Windows);
        assert_eq!(i(r"C:\Program Files\FeatherWorks\FeatherSheet\feathersheet.exe"), Instalacao::Windows);
        assert_eq!(i("/Applications/FeatherSheet.app/Contents/MacOS/feathersheet"), Instalacao::Mac);
        assert_eq!(i("/home/ana/GitHub/feathersheet/crates/feathersheet-gui/target/release/feathersheet"), Instalacao::Desconhecida);
    }

    #[test]
    fn compara_versoes() {
        assert!(mais_nova("0.0.2", "v0.0.3"));
        assert!(mais_nova("0.0.9", "0.1.0"));
        assert!(mais_nova("0.1.9", "0.1.10"));
        assert!(!mais_nova("0.0.3", "v0.0.3"));
        assert!(!mais_nova("0.1.0", "0.0.9"));
        assert!(!mais_nova("0.0.3", "lixo"));
        assert!(mais_nova("0.0.3", "0.0.4-alpha"));
    }

    #[test]
    fn le_a_resposta_do_github() {
        let json = r#"{"tag_name":"v0.0.3","body":"- botão de atualizar","html_url":"https://github.com/feather-works/feathersheet/releases/tag/v0.0.3","assets":[]}"#;
        let l = ler_lancamento(json).unwrap();
        assert_eq!(l.versao, "0.0.3");
        assert_eq!(l.notas, "- botão de atualizar");
        assert!(l.pagina.ends_with("/v0.0.3"));
        assert!(ler_lancamento(r#"{"message":"Not Found"}"#).is_none());
        // #128: tag que o shell interpretaria é recusada.
        assert!(ler_lancamento(r#"{"tag_name":"v1.2.3-$(curl${IFS}x|sh)"}"#).is_none());
        assert!(ler_lancamento(r#"{"tag_name":"v1.2.3 ; rm"}"#).is_none());
        assert_eq!(ler_lancamento(r#"{"tag_name":"v0.3.0-alpha"}"#).unwrap().versao, "0.3.0-alpha");
    }

    #[test]
    fn lista_escolhe_a_mais_nova_com_pre_lancamento_e_sem_rascunho() {
        let json = r#"[
            {"tag_name":"v0.2.4","prerelease":true,"draft":false},
            {"tag_name":"v0.3.0","prerelease":false,"draft":true},
            {"tag_name":"v0.2.10","prerelease":true,"draft":false},
            {"tag_name":"v0.2.2","prerelease":false,"draft":false}
        ]"#;
        assert_eq!(ler_lista(json).unwrap().versao, "0.2.10");
        assert!(ler_lista("[]").is_none());
        assert!(ler_lista(r#"{"message":"rate limit"}"#).is_none());
    }

    #[test]
    fn consulta_ao_abrir_uma_vez_por_dia() {
        assert!(consultar_ao_abrir(true, 0, 1_000_000));
        assert!(!consultar_ao_abrir(true, 1_000_000, 1_000_000 + 3600));
        assert!(consultar_ao_abrir(true, 1_000_000, 1_000_000 + 86_400));
        assert!(!consultar_ao_abrir(false, 0, 1_000_000));
    }

    #[test]
    fn roteiros_mostram_e_conferem_antes_de_instalar() {
        let (nome, deb) = roteiro(Instalacao::Deb, "0.0.3", 42).unwrap();
        assert!(nome.ends_with(".sh"));
        let baixa = deb.find("releases/download/v0.0.3/feathersheet-linux-amd64.deb").unwrap();
        let confere = deb.find("sha256sum -c").unwrap();
        let instala = deb.find("sudo apt install").unwrap();
        assert!(baixa < confere && confere < instala, "baixar, conferir e só então instalar");
        assert!(deb.contains("Nada sobre você ou suas planilhas é enviado"));

        let (_, tar) = roteiro(Instalacao::PastaDoUsuario, "0.0.3", 42).unwrap();
        assert!(tar.contains("./feathersheet-0.0.3/instalar.sh") && !tar.contains("sudo"));

        let (nome, win) = roteiro(Instalacao::Windows, "0.0.3", 42).unwrap();
        assert!(nome.ends_with(".ps1"));
        assert!(win.contains("Get-FileHash") && win.contains("Wait-Process -Id 42") && win.contains("'/S'"));
        assert!(win.find("Get-FileHash").unwrap() < win.find("Start-Process -FilePath").unwrap());
        assert!(!win.contains("Read-Host") && win.contains("MessageBox"), "roda sem console: nada de esperar Enter");

        let (nome, mac) = roteiro(Instalacao::Mac, "0.0.3", 42).unwrap();
        assert!(nome.ends_with(".command"));
        assert!(mac.contains("shasum -a 256 -c") && mac.contains("kill -0 42") && mac.contains("/Applications/FeatherSheet.app"));
        // A cópia vai para o lado antes de apagar o app antigo: cópia que falha não deixa a pessoa sem programa.
        assert!(mac.find("cp -R").unwrap() < mac.find("rm -rf /Applications/FeatherSheet.app\n").unwrap());
        // #167: o nome que o release publica e a soma do próprio .dmg.
        let esperado = dmg("0.0.3", cfg!(target_arch = "aarch64"));
        assert!(mac.contains(&format!("releases/download/v0.0.3/{esperado}\n")) && mac.contains(&format!("v0.0.3/{esperado}.sha256")), "{mac}");
        assert_eq!(dmg("0.3.5", true), "FeatherSheet-0.3.5-macos-apple-silicon.dmg");
        assert_eq!(dmg("0.3.5", false), "FeatherSheet-0.3.5-macos-intel.dmg");

        assert!(roteiro(Instalacao::Desconhecida, "0.0.3", 42).is_none());
    }

    /// O roteiro sai na língua do app, sem aspa a mais (quebraria o bash e o PowerShell).
    #[test]
    fn roteiro_sai_na_lingua_do_app_sem_aspas_novas() {
        for inst in [Instalacao::Windows, Instalacao::Mac] {
            let (_, pt) = roteiro(inst, "0.0.3", 42).unwrap();
            crate::idioma::definir_na_thread("fr-FR");
            let (_, fr) = roteiro(inst, "0.0.3", 42).unwrap();
            crate::idioma::definir_na_thread("pt-BR");
            assert!(fr.contains("Téléchargement de la version 0.0.3 depuis GitHub"), "{fr}");
            assert!(!fr.contains("Baixando"), "sobrou português: {fr}");
            for aspa in ['\'', '"', '`', '$'] {
                assert_eq!(fr.matches(aspa).count(), pt.matches(aspa).count(), "{aspa:?} a mais ou a menos");
            }
        }
    }
}
