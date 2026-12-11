' Bloco With numa aba pelo nome, com fonte e largura de coluna.
'@abas Dados, Relatorio
'@espera Relatorio!A1 = Relatório mensal
'@espera Relatorio!A2 = Região
'@espera Relatorio!B2 = Valor
'@espera Relatorio!C1 = TRUE
Sub Teste()
    With Worksheets("Relatorio")
        .Range("A1").Value = "Relatório mensal"
        .Range("A1").Font.Bold = True
        .Range("A1").Font.Size = 14
        .Cells(2, 1).Value = "Região"
        .Cells(2, 2).Value = "Valor"
        With .Range("A2:B2")
            .Font.Bold = True
            .Interior.ColorIndex = 15
        End With
        .Columns("A:B").ColumnWidth = 20
        .Range("C1").Value = .Range("A1").Font.Bold
    End With
End Sub
