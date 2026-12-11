' Auditoria: ler Hidden de linha/coluna (Rows, Columns, EntireRow), VLookup com 4º argumento variável e omitido,
' Sum de coluna inteira vazia e de coluna com dados que começam abaixo da linha 1.
'@dados B3 = 1 | 5
'@dados B4 = 3 | 6
'@dados B5 = 5 | 7
'@espera H1 = TRUE
'@espera H2 = TRUE
'@espera H3 = FALSE
'@espera H4 = TRUE
'@espera H5 = 6
'@espera H6 = 7
'@espera H7 = 0
'@espera H8 = 9
'@espera H9 = 6
Sub Teste()
    Dim exato As Boolean
    Rows(4).Hidden = True
    Columns("D").Hidden = True
    Range("H1").Value = Rows(4).Hidden
    Range("H2").Value = Columns("D").Hidden
    Range("H3").Value = Rows(3).Hidden
    Range("H4").Value = Range("A4").EntireRow.Hidden
    exato = False
    Range("H5").Value = Application.VLookup(3, Range("B3:C5"), 2, exato)
    Range("H6").Value = Application.VLookup(6, Range("B3:C5"), 2)
    Range("H7").Value = Application.Sum(Range("G:G"))
    Range("H8").Value = Application.Sum(Range("B:B"))
    Range("H9").Value = WorksheetFunction.VLookup(4, Range("B3:C5"), 2, True)
End Sub
