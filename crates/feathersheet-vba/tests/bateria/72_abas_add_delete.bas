' Worksheets.Add no fim com nome, procura a aba num For Each, apaga outra sem perguntar e conta as abas.
'@abas Base, Velha
'@espera Base!A1 = 2
'@espera Base!A2 = TRUE
'@espera Base!A3 = Relatorio
'@espera Relatorio!A1 = ok
Sub Teste()
    Dim ws As Worksheet, achou As Boolean
    Set ws = Worksheets.Add(After:=Worksheets(Worksheets.Count))
    ws.Name = "Relatorio"
    ws.Range("A1").Value = "ok"
    For Each ws In Worksheets
        If ws.Name = "Relatorio" Then achou = True
    Next ws
    Application.DisplayAlerts = False
    Worksheets("Velha").Delete
    Application.DisplayAlerts = True
    Worksheets("Base").Range("A1").Value = Worksheets.Count
    Worksheets("Base").Range("A2").Value = achou
    Worksheets("Base").Range("A3").Value = Worksheets(Worksheets.Count).Name
End Sub
