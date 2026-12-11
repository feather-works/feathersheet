' Percorre as abas da pasta e consolida o total de cada uma numa aba de resumo.
'@abas Resumo, Jan, Fev, Mar
'@dados Jan!B1 = 10
'@dados Jan!B2 = 20
'@dados Fev!B1 = 5
'@dados Mar!B1 = 100
'@dados Mar!B2 = 1
'@espera Resumo!A1 = Jan
'@espera Resumo!B1 = 30
'@espera Resumo!A2 = Fev
'@espera Resumo!B2 = 5
'@espera Resumo!A3 = Mar
'@espera Resumo!B3 = 101
'@espera Resumo!B4 = 136
Sub Teste()
    Dim ws As Worksheet, linha As Long, total As Double
    linha = 1
    For Each ws In ThisWorkbook.Worksheets
        If ws.Name <> "Resumo" Then
            Sheets("Resumo").Cells(linha, 1).Value = ws.Name
            Sheets("Resumo").Cells(linha, 2).Value = Application.WorksheetFunction.Sum(ws.Range("B:B"))
            total = total + Sheets("Resumo").Cells(linha, 2).Value
            linha = linha + 1
        End If
    Next ws
    Sheets("Resumo").Cells(linha, 2).Value = total
End Sub
