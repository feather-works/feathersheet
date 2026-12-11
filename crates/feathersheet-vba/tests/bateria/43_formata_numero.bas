' NumberFormat, alinhamento e AutoFit: o valor fica, o formato é lido de volta.
'@dados A1 = 1234.5
'@espera B1 = fmt 0.00
'@espera A1 = 1234.5
'@espera B2 = 1234.5
Sub Teste()
    With Range("A1")
        .NumberFormat = "0.00"
        .HorizontalAlignment = xlCenter
        .Font.Color = vbRed
    End With
    Columns("A").AutoFit
    Range("B1").Value = "fmt " & Range("A1").NumberFormat
    Range("B2").Value = Range("A1").Value
End Sub
