' AutoFiltro por região, conta as linhas visíveis e copia só o visível.
'@abas Base, Norte
'@dados Base!A1 = Cliente | Regiao | Valor
'@dados Base!A2 = A | Norte | 10
'@dados Base!A3 = B | Sul | 20
'@dados Base!A4 = C | Norte | 30
'@dados Base!A5 = D | Leste | 40
'@dados Base!A6 = E | Norte | 50
'@espera Base!E1 = 3
'@espera Norte!A1 = Cliente
'@espera Norte!A2 = A
'@espera Norte!A3 = C
'@espera Norte!C4 = 50
'@espera Norte!A5 = 
'@espera Base!E2 = FALSE
Sub Teste()
    Dim ws As Worksheet
    Set ws = Worksheets("Base")
    ws.Range("A1:C6").AutoFilter Field:=2, Criteria1:="Norte"
    ws.Range("E1").Value = ws.Range("A2:A6").SpecialCells(xlCellTypeVisible).Count
    ws.Range("A1:C6").SpecialCells(xlCellTypeVisible).Copy Worksheets("Norte").Range("A1")
    ws.AutoFilterMode = False
    ws.Range("E2").Value = ws.Rows(3).Hidden
End Sub
