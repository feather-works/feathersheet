' Cria aba no fim com nome, escreve nela e apaga outra sem perguntar.
'@abas Planilha1, Velha
'@espera Nova!A1 = criada
'@espera Planilha1!A1 = 2
'@espera Planilha1!A2 = Nova
Sub Teste()
    Dim ws As Worksheet
    Set ws = Sheets.Add(After:=Sheets(Sheets.Count))
    ws.Name = "Nova"
    Worksheets("Nova").Range("A1").Value = "criada"
    Application.DisplayAlerts = False
    Sheets("Velha").Delete
    Application.DisplayAlerts = True
    Worksheets(1).Range("A1").Value = Worksheets.Count
    Worksheets(1).Range("A2").Value = Worksheets(Worksheets.Count).Name
End Sub
