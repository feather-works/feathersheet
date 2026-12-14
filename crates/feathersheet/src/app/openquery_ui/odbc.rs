//! FeatherQuery ▸ Banco de dados ▸ ODBC (#70): Oracle, Access, DB2, Informix e o que tiver driver ODBC na máquina.
//! O gerenciador de drivers do sistema (`libodbc.so.2` do unixODBC, `odbc32.dll` no Windows) é carregado só na
//! hora de conectar (`libloading`): o app abre sem ele, e sem ele este tipo só avisa.
//!
//! - Servidor = nome do DSN ou a cadeia de conexão inteira (`Driver={...};Dbq=C:\base.accdb`). A senha nunca vai
//!   na cadeia gravada: vai no campo Senha, que entra como `PWD` só na conexão.
//! - Só leitura: modo `SQL_MODE_READ_ONLY` (aviso ao driver), transação manual desfeita no fim de cada consulta e
//!   um comando só. Driver que ignora as duas coisas (alguns ignoram) depende do usuário ter só leitura.
//! - Tudo é lido como texto UTF-16 (`SQLGetData` com `SQL_C_WCHAR`) e convertido pelo tipo da coluna.
// shortcut: macOS (iODBC usa wchar de 4 bytes) fica sem ODBC; e os filtros não vão para o servidor (a sintaxe de
// cada driver varia). Rever se aparecer pedido.
use super::*;
use std::ffi::c_void;
use std::ptr::null_mut;

type H = *mut c_void;
type Ret = i16;
const SQL_HANDLE_ENV: i16 = 1;
const SQL_HANDLE_DBC: i16 = 2;
const SQL_HANDLE_STMT: i16 = 3;
const SQL_NO_DATA: Ret = 100;
const SQL_NULL_DATA: isize = -1;
const SQL_C_WCHAR: i16 = -8;

fn ok(r: Ret) -> bool { r == 0 || r == 1 }

/// As funções do gerenciador de drivers, carregadas uma vez.
struct Funcoes {
    alloc: unsafe extern "system" fn(i16, H, *mut H) -> Ret,
    free: unsafe extern "system" fn(i16, H) -> Ret,
    set_env: unsafe extern "system" fn(H, i32, H, i32) -> Ret,
    set_con: unsafe extern "system" fn(H, i32, H, i32) -> Ret,
    conectar: unsafe extern "system" fn(H, H, *const u16, i16, *mut u16, i16, *mut i16, u16) -> Ret,
    desconectar: unsafe extern "system" fn(H) -> Ret,
    exec: unsafe extern "system" fn(H, *const u16, i32) -> Ret,
    ncols: unsafe extern "system" fn(H, *mut i16) -> Ret,
    descrever: unsafe extern "system" fn(H, u16, *mut u16, i16, *mut i16, *mut i16, *mut usize, *mut i16, *mut i16) -> Ret,
    fetch: unsafe extern "system" fn(H) -> Ret,
    get_data: unsafe extern "system" fn(H, u16, i16, H, isize, *mut isize) -> Ret,
    tabelas: unsafe extern "system" fn(H, *const u16, i16, *const u16, i16, *const u16, i16, *const u16, i16) -> Ret,
    info: unsafe extern "system" fn(H, u16, H, i16, *mut i16) -> Ret,
    diag: unsafe extern "system" fn(i16, H, i16, *mut u16, *mut i32, *mut u16, i16, *mut i16) -> Ret,
    end_tran: unsafe extern "system" fn(i16, H, i16) -> Ret,
}

fn funcoes() -> Result<&'static Funcoes, String> {
    static F: std::sync::OnceLock<Result<Funcoes, String>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        if cfg!(target_os = "macos") { return Err(tr!("ODBC ainda não funciona no macOS.").into()); }
        let nomes: &[&str] = if cfg!(windows) { &["odbc32.dll"] } else { &["libodbc.so.2", "libodbc.so.1", "libodbc.so"] };
        // SAFETY: a biblioteca do gerenciador de drivers não roda código de risco ao carregar; fica viva até o fim.
        let lib = nomes.iter().find_map(|n| unsafe { libloading::Library::new(n) }.ok())
            .ok_or_else(|| tr!("O ODBC não está instalado (no Linux, o pacote unixodbc).").to_string())?;
        let lib: &'static libloading::Library = Box::leak(Box::new(lib));
        // SAFETY: as assinaturas são as da especificação ODBC 3 (sql.h/sqlext.h), versões W com SQLWCHAR de 16 bits.
        unsafe {
            macro_rules! f { ($n:literal) => { *lib.get($n).map_err(|e| e.to_string())? } }
            Ok(Funcoes {
                alloc: f!(b"SQLAllocHandle\0"), free: f!(b"SQLFreeHandle\0"), set_env: f!(b"SQLSetEnvAttr\0"),
                set_con: f!(b"SQLSetConnectAttrW\0"), conectar: f!(b"SQLDriverConnectW\0"), desconectar: f!(b"SQLDisconnect\0"),
                exec: f!(b"SQLExecDirectW\0"), ncols: f!(b"SQLNumResultCols\0"), descrever: f!(b"SQLDescribeColW\0"),
                fetch: f!(b"SQLFetch\0"), get_data: f!(b"SQLGetData\0"), tabelas: f!(b"SQLTablesW\0"),
                info: f!(b"SQLGetInfoW\0"), diag: f!(b"SQLGetDiagRecW\0"), end_tran: f!(b"SQLEndTran\0"),
            })
        }
    }).as_ref().map_err(Clone::clone)
}

fn u16s(t: &str) -> Vec<u16> { t.encode_utf16().collect() }

/// A mensagem do driver (a primeira), sem o prefixo `[unixODBC]`.
fn mensagem(f: &Funcoes, tipo: i16, h: H) -> String {
    let (mut estado, mut nativo, mut msg, mut n) = ([0u16; 6], 0i32, [0u16; 1024], 0i16);
    // SAFETY: buffers com o tamanho declarado.
    let r = unsafe { (f.diag)(tipo, h, 1, estado.as_mut_ptr(), &mut nativo, msg.as_mut_ptr(), msg.len() as i16, &mut n) };
    if !ok(r) { return tr!("O driver ODBC recusou a operação.").into(); }
    let t = String::from_utf16_lossy(&msg[..(n.max(0) as usize).min(msg.len())]);
    t.rsplit(']').next().unwrap_or(&t).trim().to_owned()
}

/// Uma conexão aberta (ambiente + conexão), fechada no `Drop` com a transação desfeita.
pub(super) struct Conexao { f: &'static Funcoes, env: H, dbc: H, aspas: String }

// SAFETY: as alças ODBC podem passar de thread desde que uma só as use por vez (o `&mut` garante).
unsafe impl Send for Conexao {}

impl Drop for Conexao {
    fn drop(&mut self) {
        // SAFETY: alças criadas em `conectar`, liberadas uma vez.
        unsafe {
            (self.f.end_tran)(SQL_HANDLE_DBC, self.dbc, 1);
            (self.f.desconectar)(self.dbc);
            (self.f.free)(SQL_HANDLE_DBC, self.dbc);
            (self.f.free)(SQL_HANDLE_ENV, self.env);
        }
    }
}

/// A cadeia de conexão do formulário: o DSN vira `DSN=…`; usuário e senha entram como `UID`/`PWD`.
pub(super) fn cadeia(servidor: &str, usuario: &str, senha: &str) -> Result<String, String> {
    let s = servidor.trim().trim_end_matches(';');
    let baixa = s.to_lowercase().replace(' ', "");
    if baixa.contains("pwd=") || baixa.contains("password=") {
        return Err(tr!("Tire a senha da cadeia de conexão e escreva no campo Senha (a cadeia vai para o arquivo).").into());
    }
    // A cadeia vem do arquivo ao reler: driver por caminho (`Driver=/x.so`, `\\host\x.dll`) ou FILEDSN/SAVEFILE
    // fariam o arquivo escolher que biblioteca carregar ou onde gravar (#202). Só driver instalado, pelo nome.
    for par in s.split(';') {
        let (chave, valor) = par.split_once('=').unwrap_or((par, ""));
        let chave = chave.trim().to_ascii_lowercase();
        if matches!(chave.as_str(), "filedsn" | "savefile") || (chave == "driver" && valor.contains(['/', '\\'])) {
            return Err(tr!("Na cadeia ODBC, use o nome de um driver instalado (Driver={…}), sem caminho de arquivo nem FILEDSN/SAVEFILE.").into());
        }
    }
    let chaves = |v: &str| format!("{{{}}}", v.replace('}', "}}"));
    let mut c = if s.contains('=') { s.to_owned() } else { format!("DSN={}", chaves(s)) };
    if !usuario.trim().is_empty() { c += &format!(";UID={}", chaves(usuario.trim())); }
    if !senha.is_empty() { c += &format!(";PWD={}", chaves(senha)); }
    Ok(c)
}

pub(super) fn conectar(c: &banco::Conexao, senha: &str) -> Result<Conexao, String> {
    if c.servidor.trim().is_empty() { return Err(tr!("Escreva o nome do DSN ou a cadeia de conexão ODBC.").into()); }
    let texto = u16s(&cadeia(&c.servidor, &c.usuario, senha)?);
    let f = funcoes()?;
    let (mut env, mut dbc) = (null_mut(), null_mut());
    // SAFETY: sequência padrão do ODBC 3; cada alça é conferida antes do uso e liberada no Drop.
    unsafe {
        if !ok((f.alloc)(SQL_HANDLE_ENV, null_mut(), &mut env)) { return Err(tr!("O ODBC não está instalado (no Linux, o pacote unixodbc).").into()); }
        (f.set_env)(env, 200, 3 as H, 0); // SQL_ATTR_ODBC_VERSION = SQL_OV_ODBC3
        if !ok((f.alloc)(SQL_HANDLE_DBC, env, &mut dbc)) { (f.free)(SQL_HANDLE_ENV, env); return Err(tr!("O driver ODBC recusou a operação.").into()); }
        let mut con = Conexao { f, env, dbc, aspas: "\"".into() };
        (f.set_con)(dbc, 103, 15 as H, -5); // SQL_ATTR_LOGIN_TIMEOUT
        let r = (f.conectar)(dbc, null_mut(), texto.as_ptr(), texto.len() as i16, null_mut(), 0, null_mut(), 0);
        if !ok(r) {
            let m = mensagem(f, SQL_HANDLE_DBC, dbc);
            (f.free)(SQL_HANDLE_DBC, dbc);
            (f.free)(SQL_HANDLE_ENV, env);
            std::mem::forget(con);
            return Err(m);
        }
        (f.set_con)(dbc, 101, 1 as H, -5); // SQL_ATTR_ACCESS_MODE = SQL_MODE_READ_ONLY
        (f.set_con)(dbc, 102, null_mut(), -5); // SQL_ATTR_AUTOCOMMIT = OFF: tudo volta no ROLLBACK
        let (mut q, mut n) = ([0u16; 8], 0i16);
        if ok((f.info)(dbc, 29, q.as_mut_ptr() as H, (q.len() * 2) as i16, &mut n)) { // SQL_IDENTIFIER_QUOTE_CHAR
            let a = String::from_utf16_lossy(&q[..(n.max(0) as usize / 2).min(q.len())]).trim().to_owned();
            if !a.is_empty() { con.aspas = a; }
        }
        Ok(con)
    }
}

impl Conexao {
    /// O nome entre as aspas do driver (no Access, `` ` ``).
    pub(super) fn citar(&self, nome: &str) -> String {
        let a = &self.aspas;
        format!("{a}{}{a}", nome.replace(a.as_str(), &a.repeat(2)))
    }

    /// Roda o SQL e lê até `maximo` linhas; passou de `limite`, erro. A transação é desfeita no fim.
    pub(super) fn consultar(&mut self, sql: &str, maximo: Option<usize>, limite: usize) -> Result<Tabela, String> {
        let texto = u16s(sql);
        let lido = self.com_comando(|f, st| unsafe { (f.exec)(st, texto.as_ptr(), texto.len() as i32) }, maximo, limite);
        // SAFETY: alça de conexão viva.
        unsafe { (self.f.end_tran)(SQL_HANDLE_DBC, self.dbc, 1); }
        lido
    }

    /// As tabelas e views: (esquema, nome).
    pub(super) fn tabelas(&mut self, maximo: usize) -> Result<Vec<(String, String)>, String> {
        let tipos = u16s("TABLE,VIEW");
        let t = self.com_comando(|f, st| unsafe {
            (f.tabelas)(st, std::ptr::null(), 0, std::ptr::null(), 0, std::ptr::null(), 0, tipos.as_ptr(), tipos.len() as i16)
        }, Some(maximo), usize::MAX)?;
        let txt = |v: Option<&Value>| v.map(feathersheet_core::celulas::values::to_text).unwrap_or_default();
        Ok(t.linhas.iter().map(|l| (txt(l.get(1)), txt(l.get(2)))).filter(|(_, n)| !n.is_empty()).collect())
    }

    fn com_comando(&mut self, rodar: impl FnOnce(&Funcoes, H) -> Ret, maximo: Option<usize>, limite: usize) -> Result<Tabela, String> {
        let f = self.f;
        let mut st = null_mut();
        // SAFETY: a alça do comando é liberada em todos os caminhos pelo `Comando`.
        unsafe { if !ok((f.alloc)(SQL_HANDLE_STMT, self.dbc, &mut st)) { return Err(mensagem(f, SQL_HANDLE_DBC, self.dbc)); } }
        struct Comando(&'static Funcoes, H);
        impl Drop for Comando { fn drop(&mut self) { unsafe { (self.0.free)(SQL_HANDLE_STMT, self.1); } } }
        let _c = Comando(f, st);
        let r = rodar(f, st);
        if !ok(r) && r != SQL_NO_DATA { return Err(mensagem(f, SQL_HANDLE_STMT, st)); }
        let mut n = 0i16;
        // SAFETY: alça viva; buffers com o tamanho declarado.
        unsafe { (f.ncols)(st, &mut n); }
        if n <= 0 { return Err(tr!("O SQL não devolveu linhas (use um SELECT).").into()); }
        let mut cabecalho = Vec::new();
        let mut tipos = Vec::new();
        for i in 1..=n as u16 {
            let (mut nome, mut tam, mut tipo, mut col, mut dec, mut nulo) = ([0u16; 256], 0i16, 0i16, 0usize, 0i16, 0i16);
            unsafe { (f.descrever)(st, i, nome.as_mut_ptr(), nome.len() as i16, &mut tam, &mut tipo, &mut col, &mut dec, &mut nulo); }
            cabecalho.push(String::from_utf16_lossy(&nome[..(tam.max(0) as usize).min(nome.len())]));
            tipos.push(tipo);
        }
        let mut linhas = Vec::new();
        let mut buf = vec![0u16; 4096];
        loop {
            if maximo.is_some_and(|m| linhas.len() >= m) { break; }
            let r = unsafe { (f.fetch)(st) };
            if r == SQL_NO_DATA { break; }
            if !ok(r) { return Err(mensagem(f, SQL_HANDLE_STMT, st)); }
            if linhas.len() >= limite {
                use banco::LIMITE_LINHAS;
                return Err(trf!("A consulta passa de {LIMITE_LINHAS} linhas: escreva um SQL com filtro."));
            }
            let mut linha = Vec::with_capacity(n as usize);
            for (i, &tipo) in tipos.iter().enumerate() {
                // Texto longo vem aos pedaços: cada volta devolve o buffer cheio menos o zero do fim.
                let mut texto: Option<String> = None;
                loop {
                    let mut ind = 0isize;
                    let r = unsafe { (f.get_data)(st, i as u16 + 1, SQL_C_WCHAR, buf.as_mut_ptr() as H, (buf.len() * 2) as isize, &mut ind) };
                    if r == SQL_NO_DATA { break; }
                    if !ok(r) { return Err(mensagem(f, SQL_HANDLE_STMT, st)); }
                    if ind == SQL_NULL_DATA { break; }
                    let cheio = r == 1 && (ind < 0 || ind as usize >= buf.len() * 2);
                    let chars = if cheio { buf.len() - 1 } else { (ind.max(0) as usize / 2).min(buf.len() - 1) };
                    texto.get_or_insert_with(String::new).push_str(&String::from_utf16_lossy(&buf[..chars]));
                    if !cheio { break; }
                }
                linha.push(valor(texto, tipo));
            }
            linhas.push(linha);
        }
        Ok(Tabela { cabecalho, linhas })
    }
}

/// O texto do driver → célula, pelo tipo SQL da coluna.
fn valor(texto: Option<String>, tipo: i16) -> Value {
    let Some(t) = texto else { return Value::Empty };
    match tipo {
        // SMALLINT, INTEGER, BIGINT, TINYINT, DECIMAL, NUMERIC, FLOAT, REAL, DOUBLE
        2..=8 | -6..=-5 => super::banco::numero_do_texto(&t),
        -7 => Value::Bool(t.trim() == "1"), // BIT
        -2 | -3 | -4 => { let len = t.len() / 2; Value::Text(feathersheet_core::trf!("[binário, {len} bytes]")) }
        // DATE, TIMESTAMP: sem a fração zerada (`2026-12-01 14:30:00.000`) nem a hora zerada.
        91 | 93 | 9 | 11 => {
            let t = t.trim();
            let t = t.strip_suffix(".000").or_else(|| t.strip_suffix(".0")).unwrap_or(t);
            Value::Text(t.strip_suffix(" 00:00:00").unwrap_or(t).to_owned())
        }
        _ => Value::Text(t),
    }
}

/// O servidor ODBC dentro da origem gravada (`odbc://usuario@SERVIDOR:0/`): sem `/`, `:`, `@`, `?`, `%` nem `▸`.
pub(super) fn codificar(s: &str) -> String {
    s.chars().map(|c| if "%/:@?▸".contains(c) || c.is_control() { c.to_string().bytes().map(|b| format!("%{b:02X}")).collect() } else { c.to_string() }).collect()
}

pub(super) fn decodificar(s: &str) -> String {
    let b = s.as_bytes();
    let mut saida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => { saida.push(v); i += 3; }
            (c, _) => { saida.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&saida).into_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cadeia_sem_senha_gravada_e_origem_que_volta() {
        assert_eq!(cadeia("Vendas", "ana", "s}e").unwrap(), "DSN={Vendas};UID={ana};PWD={s}}e}");
        assert_eq!(cadeia("Driver={Microsoft Access Driver (*.mdb, *.accdb)};Dbq=C:\\b.accdb;", "", "").unwrap(),
            "Driver={Microsoft Access Driver (*.mdb, *.accdb)};Dbq=C:\\b.accdb");
        assert!(cadeia("DSN=x;PWD=123", "", "").is_err());
        assert!(cadeia("DSN=x; Password = 1", "", "").is_err());
        for nao in ["Driver=/tmp/x.so;Database=a", "Driver={\\\\h\\s\\x.dll}", "FILEDSN=/tmp/a.dsn", "DSN=a;SaveFile=/tmp/b"] {
            assert!(cadeia(nao, "", "").is_err(), "{nao}");
        }
        assert!(cadeia("Driver={SQLite3};Database=/tmp/a.db", "", "").is_ok(), "caminho do banco pode");
        let s = "Driver={X};Dbq=C:\\a b/c.accdb;Opt=50%@?";
        assert!(!codificar(s).contains([':', '/', '@', '?']));
        assert_eq!(decodificar(&codificar(s)), s);
        let c = banco::Conexao { tipo: banco::Tipo::Odbc, servidor: s.into(), porta: "0".into(), banco: String::new(), usuario: "ana".into(), ssl: false };
        let o = format!("{} ▸ dbo.t", c.origem());
        assert_eq!(banco::Conexao::da_origem(&o), Some((c, Some("dbo.t".into()))));
    }

    #[test]
    fn valores_pelo_tipo_sql() {
        assert_eq!(valor(Some("12.50".into()), 3), Value::Number(12.5));
        assert_eq!(valor(Some("9007199254740993".into()), -5), Value::Text("9007199254740993".into()));
        assert_eq!(valor(Some("1".into()), -7), Value::Bool(true));
        assert_eq!(valor(Some("2026-12-01 00:00:00".into()), 93), Value::Text("2026-12-01".into()));
        assert_eq!(valor(Some("2026-12-01 14:30:00.000".into()), 93), Value::Text("2026-12-01 14:30:00".into()));
        assert_eq!(valor(None, 12), Value::Empty);
    }

    /// Contra um driver de verdade, cadastrado pelo nome (`ODBCSYSINI` com um `odbcinst.ini` que tenha `[SQLite3]`):
    /// `FEATHERSHEET_TESTE_ODBC='Driver={SQLite3};Database=/tmp/x.db'`
    /// com a tabela `pedidos(id, cliente, total)` (2 linhas) e um texto de 10 mil caracteres na coluna `obs`.
    #[test]
    #[ignore]
    fn odbc_de_verdade() {
        let cad = std::env::var("FEATHERSHEET_TESTE_ODBC").expect("FEATHERSHEET_TESTE_ODBC");
        let c = banco::Conexao { tipo: banco::Tipo::Odbc, servidor: cad, porta: "0".into(), banco: String::new(), usuario: String::new(), ssl: false };
        let (itens, _) = banco::listar(&c, "", "").unwrap();
        let nomes: Vec<&str> = itens.iter().map(|i| i.nome.as_str()).collect();
        assert!(nomes.contains(&"pedidos"), "{nomes:?}");
        let item = itens.into_iter().find(|i| i.nome == "pedidos").unwrap();
        let (t, _) = item.ler().unwrap();
        eprintln!("{:?}\n{:?}", t.cabecalho, t.linhas.iter().map(|l| l.iter().map(|v| format!("{v:?}").chars().take(30).collect::<String>()).collect::<Vec<_>>()).collect::<Vec<_>>());
        assert_eq!(t.cabecalho[..3], ["id", "cliente", "total"]);
        assert_eq!(t.linhas[0][1..3], [Value::Text("João".into()), Value::Number(10.5)]);
        assert!(matches!(&t.linhas[0][3], Value::Text(o) if o.chars().count() == 10_000), "texto longo inteiro");
        let (itens, _) = banco::listar(&c, "", "SELECT cliente FROM pedidos WHERE total > 5").unwrap();
        assert_eq!(itens.into_iter().next().unwrap().ler().unwrap().0.linhas, [[Value::Text("João".into())]]);
        assert_eq!(banco::ler_item(&c, "", &banco::sql_previa(c.tipo, "SELECT * FROM pedidos", 1)).unwrap().linhas.len(), 1);
        // A gravação volta no fim (transação desfeita), mesmo com driver que aceite o comando.
        let _ = banco::listar(&c, "", "DELETE FROM pedidos");
        assert_eq!(banco::ler_item(&c, "", "SELECT COUNT(*) AS n FROM pedidos").unwrap().linhas, [[Value::Number(2.0)]]);
        assert!(banco::listar(&c, "", "SELECT 1; DELETE FROM pedidos").is_err(), "um comando só");
        assert!(banco::listar(&c, "", "SELECT * FROM nao_existe").is_err());
    }
}
